"""What a file may cost. A statement is untrusted, so each limit is checked before the work it bounds."""

from __future__ import annotations

import io
import resource
import zipfile
from xml.etree import ElementTree

from openpyxl.utils.cell import range_boundaries

from .errors import OpenError

MAX_FILE_BYTES = 20 * 1024 * 1024
MAX_PAGES = 500
MAX_ROWS = 50_000  # in one sheet
MAX_CELLS = 2_000_000  # in one sheet, filled out to a rectangle
MAX_ELEMENTS = 5_000_000  # XML elements in a workbook: each one costs memory, cell or not
MAX_UNZIPPED_BYTES = 100 * 1024 * 1024
MAX_ZIP_ENTRIES = 10_000
MAX_CPU_SECONDS = 60


def limit_cpu() -> None:
    """The system ends the process (SIGXCPU) once it has used this much processor time."""
    _, hard = resource.getrlimit(resource.RLIMIT_CPU)
    resource.setrlimit(resource.RLIMIT_CPU, (MAX_CPU_SECONDS, hard))


def check_pages(count: int) -> None:
    if count > MAX_PAGES:
        raise OpenError("too_many_pages")


def check_grid(rows: int, columns: int) -> None:
    if rows > MAX_ROWS:
        raise OpenError("too_many_rows")
    if rows * columns > MAX_CELLS:
        raise OpenError("too_many_cells")


def check_zip(archive: zipfile.ZipFile) -> None:
    """By the sizes the archive declares: zipfile never hands out more than an entry declares."""
    entries = archive.infolist()
    if len(entries) > MAX_ZIP_ENTRIES or sum(e.file_size for e in entries) > MAX_UNZIPPED_BYTES:
        raise OpenError("unzipped_too_large")
    # Other methods can unpack without bound in one step, and no workbook uses them.
    if any(e.compress_type not in (zipfile.ZIP_STORED, zipfile.ZIP_DEFLATED) for e in entries):
        raise OpenError("corrupt_file")


def check_workbook(data: bytes) -> None:
    """Looks through an xlsx before openpyxl loads it, which makes an object for every cell of every
    merged or linked range: a few bytes can ask for billions."""
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        check_zip(archive)
        cells = elements = 0
        for entry in archive.infolist():
            rows = 0
            with archive.open(entry) as part:
                try:
                    for _, element in ElementTree.iterparse(part):
                        elements += 1
                        tag = element.tag.rpartition("}")[2]
                        if tag == "row":
                            rows += 1
                        elif tag == "c":
                            cells += 1
                        elif tag in ("mergeCell", "hyperlink") and element.get("ref"):
                            cells += _area(element.get("ref"))
                        check_grid(rows, 0)
                        if cells > MAX_CELLS or elements > MAX_ELEMENTS:
                            raise OpenError("too_many_cells")
                        element.clear()
                except ElementTree.ParseError:
                    continue  # not XML, so openpyxl makes no cells from it


def _area(reference: str) -> int:
    left, top, right, bottom = range_boundaries(reference)
    if None in (left, top, right, bottom):  # a whole row or column
        return MAX_CELLS + 1
    return (right - left + 1) * (bottom - top + 1)
