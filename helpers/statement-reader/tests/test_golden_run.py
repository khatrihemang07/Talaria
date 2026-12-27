"""The golden run over a private folder, here one made of synthetic files under telling names."""

import json
import shutil

from tests.golden.compare import summarise
from tests.golden.run_golden import FOLDER_ENV, main

from .conftest import FILES


def private_folder(tmp_path, sources: list[str]):
    folder = tmp_path / "private"
    (folder / "statements").mkdir(parents=True)
    (folder / "expected").mkdir()
    (folder / "passwords.json").write_text(json.dumps({"bank": ["synth1234"]}))
    for number, source in enumerate(sources):
        name = f"SECRET-NAME-{number}{source[source.rindex('.'):]}"
        shutil.copy(FILES / source, folder / "statements" / name)
        planted = json.loads((FILES / "expected" / f"{source[:source.rindex('.')]}.json").read_text())
        planted["statements"] = [s | {"checks": []} for s in planted["statements"]]
        expected = summarise(planted)
        for statement in expected["statements"]:
            del statement["mask"]
        (folder / "expected" / f"{name}.json").write_text(json.dumps(expected))
    return folder


def snapshot(folder):
    return {p.relative_to(folder): p.stat().st_mtime_ns for p in folder.rglob("*")}


def test_without_the_folder_it_says_so_and_passes(monkeypatch, capsys):
    monkeypatch.delenv(FOLDER_ENV, raising=False)
    assert main() == 0
    assert "skipping" in capsys.readouterr().out


def test_a_set_folder_with_no_statements_fails(tmp_path, monkeypatch):
    monkeypatch.setenv(FOLDER_ENV, str(tmp_path))
    assert main() == 1


def test_it_reports_indexes_and_counts_and_writes_nothing_there(tmp_path, monkeypatch, capsys):
    folder = private_folder(tmp_path, ["encrypted.pdf", "ruled_simple.pdf"])
    before = snapshot(folder)
    monkeypatch.setenv(FOLDER_ENV, str(folder))
    assert main() == 0, capsys.readouterr().out
    assert "2/2 files pass" in capsys.readouterr().out
    assert snapshot(folder) == before


def test_a_failure_shows_no_name_and_no_amount(tmp_path, monkeypatch, capsys):
    folder = private_folder(tmp_path, ["ruled_simple.pdf", "ruled_simple.pdf"])
    wrong, unreadable = sorted((folder / "expected").iterdir())
    expected = json.loads(wrong.read_text())
    expected["statements"][0]["debit_paise"] = 987654321
    wrong.write_text(json.dumps(expected))
    unreadable.write_text("SECRET-CONTENT")
    monkeypatch.setenv(FOLDER_ENV, str(folder))
    assert main() == 1
    printed = capsys.readouterr().out
    assert "0/2 files pass" in printed and "s0.debit_paise differs" in printed
    assert "SECRET" not in printed and "987654321" not in printed
