"""A file is untrusted: each limit ends in a clear outcome, never a crash or an exhausted machine."""

import io
import zipfile

import openpyxl
import pymupdf
import pytest

from statement_reader import limits
from statement_reader.cli import process
from statement_reader.contract import Request

from .conftest import FILES


def outcome(path, passwords=(), decrypted_out=None) -> tuple[str, str | None]:
    result = process(Request(str(path), list(passwords), decrypted_out and str(decrypted_out)))
    return result.outcome, result.diagnostics.code


def workbook(path, edit=None) -> str:
    book = openpyxl.Workbook()
    book.active.append(["Date", "Narration", "Amount"])
    if edit:
        edit(book.active)
    book.save(path)
    return str(path)


def with_entry(path, name: str, data: bytes, method=zipfile.ZIP_DEFLATED) -> None:
    with zipfile.ZipFile(path, "a", compression=method) as archive:
        archive.writestr(name, data)


def test_the_limits_are_the_documented_ones():
    assert limits.MAX_FILE_BYTES == 20 * 1024 * 1024
    assert (limits.MAX_PAGES, limits.MAX_ROWS, limits.MAX_CELLS) == (500, 50_000, 2_000_000)
    assert limits.MAX_UNZIPPED_BYTES == 100 * 1024 * 1024


def test_a_file_over_the_size_limit_is_refused_without_being_read(tmp_path):
    path = tmp_path / "big.csv"
    with open(path, "wb") as handle:
        handle.truncate(limits.MAX_FILE_BYTES + 1)
    assert outcome(path) == ("unsupported", "file_too_large")


def test_a_pdf_with_too_many_pages_is_refused(tmp_path, monkeypatch):
    monkeypatch.setattr(limits, "MAX_PAGES", 2)
    assert outcome(FILES / "consolidated.pdf") == ("unsupported", "too_many_pages")


def test_an_encrypted_pdf_with_too_many_pages_leaves_no_decrypted_copy(tmp_path, monkeypatch):
    monkeypatch.setattr(limits, "MAX_PAGES", 0)
    out = tmp_path / "copy.pdf"
    assert outcome(FILES / "encrypted.pdf", ["synth1234"], out) == ("unsupported", "too_many_pages")
    assert not out.exists()


@pytest.mark.parametrize("name", ["month_first.csv", "ghost_row.xls", "encrypted_sheet.xlsx"])
def test_every_spreadsheet_format_has_a_row_limit(name, monkeypatch):
    monkeypatch.setattr(limits, "MAX_ROWS", 5)
    assert outcome(FILES / name, ["xlsx2026"]) == ("unsupported", "too_many_rows")


@pytest.mark.parametrize("name", ["month_first.csv", "ghost_row.xls"])
def test_spreadsheets_have_a_cell_limit(name, monkeypatch):
    monkeypatch.setattr(limits, "MAX_CELLS", 20)
    assert outcome(FILES / name) == ("unsupported", "too_many_cells")


def test_one_very_wide_csv_line_cannot_pad_every_row_to_its_width(tmp_path):
    path = tmp_path / "wide.csv"
    path.write_text("a,b\n" * 1000 + "," * 5000 + "\n")
    assert outcome(path) == ("unsupported", "too_many_cells")


@pytest.mark.parametrize("edit", [
    lambda sheet: sheet.cell(row=1_048_576, column=16_384, value="x"),
    lambda sheet: sheet.merge_cells("A2:C3"),
], ids=["far_cell", "merge"])
def test_a_workbook_within_the_limits_or_far_beyond_them(tmp_path, edit, monkeypatch):
    monkeypatch.setattr(limits, "MAX_CELLS", 5)
    assert outcome(workbook(tmp_path / "x.xlsx", edit))[0] == "unsupported"


def test_a_cell_far_from_the_rest_does_not_build_the_whole_sheet(tmp_path):
    path = workbook(tmp_path / "far.xlsx", lambda s: s.cell(row=1_048_576, column=16_384, value="x"))
    assert outcome(path) == ("unsupported", "too_many_rows")


@pytest.mark.parametrize("tag", ["mergeCell", "hyperlink"])
def test_a_range_covering_the_sheet_is_refused_before_the_workbook_is_loaded(tmp_path, tag, monkeypatch):
    path = tmp_path / "range.xlsx"
    workbook(path)
    with_entry(path, "xl/extra.xml", f'<a xmlns="urn:x"><{tag} ref="A1:XFD1048576"/></a>'.encode())
    monkeypatch.setattr(openpyxl, "load_workbook", lambda *a, **k: pytest.fail("loaded"))
    assert outcome(path) == ("unsupported", "too_many_cells")


def test_a_zip_that_unpacks_too_large_is_refused(tmp_path, monkeypatch):
    monkeypatch.setattr(limits, "MAX_UNZIPPED_BYTES", 1_000_000)
    path = tmp_path / "bomb.xlsx"
    workbook(path)
    with_entry(path, "xl/padding.bin", b"\0" * 2_000_000)
    assert outcome(path) == ("unsupported", "unzipped_too_large")


def test_a_zip_packed_in_a_way_no_workbook_uses_is_refused(tmp_path):
    path = tmp_path / "bz.xlsx"
    workbook(path)
    with_entry(path, "xl/padding.bin", b"\0" * 1000, zipfile.ZIP_BZIP2)
    assert outcome(path) == ("unsupported", "corrupt_file")


def test_a_decrypted_workbook_is_measured_before_it_is_tested(monkeypatch):
    monkeypatch.setattr(limits, "MAX_UNZIPPED_BYTES", 100)
    monkeypatch.setattr(zipfile.ZipFile, "testzip", lambda self: pytest.fail("unpacked"))
    assert outcome(FILES / "encrypted_sheet.xlsx", ["xlsx2026"]) == ("unsupported", "unzipped_too_large")


def test_entry_count_is_limited(tmp_path, monkeypatch):
    monkeypatch.setattr(limits, "MAX_ZIP_ENTRIES", 3)
    assert outcome(workbook(tmp_path / "x.xlsx")) == ("unsupported", "unzipped_too_large")


def test_a_pdf_made_from_pages_at_the_limit_still_opens(tmp_path, monkeypatch):
    monkeypatch.setattr(limits, "MAX_PAGES", 1)
    document = pymupdf.open()
    document.new_page()
    buffer = io.BytesIO()
    document.save(buffer)
    path = tmp_path / "one.pdf"
    path.write_bytes(buffer.getvalue())
    assert outcome(path)[0] == "no_table"


def test_a_sheet_stuffed_with_tags_that_are_not_cells_is_refused(tmp_path, monkeypatch):
    monkeypatch.setattr(limits, "MAX_ELEMENTS", 1000)
    path = tmp_path / "tags.xlsx"
    workbook(path)
    with_entry(path, "xl/extra.xml", b"<a>" + b"<x/>" * 2000 + b"</a>")
    assert outcome(path) == ("unsupported", "too_many_cells")
