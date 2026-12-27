"""Runs the reader over every real file in the private folder named by TALARIA_PRIVATE_STATEMENTS
(`statements/`, `expected/<file>.json`, `passwords.json`) and compares. Writes nothing there.

    TALARIA_PRIVATE_STATEMENTS=<folder> uv run python -m tests.golden.run_golden

The output holds indexes and counts only: no file name, password, amount or text.
"""

from __future__ import annotations

import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

from statement_reader.contract import CONTRACT_VERSION

from .compare import compare

FOLDER_ENV = "TALARIA_PRIVATE_STATEMENTS"
RUN = Path(__file__).resolve().parents[2] / "run.py"
TIMEOUT_SECONDS = 180


def flat_passwords(folder: Path) -> list[str]:
    """Every saved password, flattened across the groups in passwords.json (order kept)."""
    path = folder / "passwords.json"
    if not path.exists():
        return []
    groups = json.loads(path.read_text())
    return [p for group in groups.values() for p in group]


def check_file(file: Path, expected: Path, passwords: list[str], scratch: Path) -> tuple[list[str], dict | None]:
    request = {"version": CONTRACT_VERSION, "file_path": str(file), "passwords": passwords,
               "decrypted_out": str(scratch / "decrypted")}
    done = subprocess.run([sys.executable, "-I", "-B", str(RUN)], input=json.dumps(request),
                          capture_output=True, text=True, timeout=TIMEOUT_SECONDS, check=False)
    if done.returncode != 0:
        return [f"crashed (exit {done.returncode})"], None
    result = json.loads(done.stdout)
    return compare(json.loads(expected.read_text()), result), result


def main() -> int:
    folder = os.environ.get(FOLDER_ENV)
    if not folder:
        print(f"golden: {FOLDER_ENV} is not set; skipping")
        return 0
    private = Path(folder)
    statements = private / "statements"
    files = sorted(p for p in statements.iterdir() if p.is_file()) if statements.is_dir() else []
    if not files:
        print(f"golden: no statements in the folder {FOLDER_ENV} names")
        return 1
    passwords = flat_passwords(private)
    print(f"{'#':>3}  {'outcome':<11} {'stmts':>5} {'txns':>5}  result")
    failed = 0
    for number, file in enumerate(files, start=1):
        expected = private / "expected" / f"{file.name}.json"
        # A folder of its own for each file, so a decrypted copy lasts no longer than its check.
        with tempfile.TemporaryDirectory() as scratch:
            try:
                failures, result = check_file(file, expected, passwords, Path(scratch))
            except Exception as error:  # a traceback would name the file
                failures, result = [f"error: {type(error).__name__}"], None
        rows = result["statements"] if result else []
        failed += bool(failures)
        print(f"{number:>3}  {result['outcome'] if result else '-':<11} {len(rows):>5} "
              f"{sum(len(s['transactions']) for s in rows):>5}  {'FAIL' if failures else 'ok'}")
        for failure in failures[:8]:
            print(f"       - {failure}")
    print(f"\n{len(files) - failed}/{len(files)} files pass")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
