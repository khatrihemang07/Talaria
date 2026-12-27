"""statement-reader: a Request on stdin, a Result (contract v2) on stdout. Exit 0 unless it crashes."""

from __future__ import annotations

import dataclasses
import os
import sys
from typing import TextIO

from . import engine, limits, log
from .contract import Diagnostics, Request, Result
from .document import Document
from .errors import OpenError, ReadError
from .log import emit, stage
from .open.sniff import Sniffed, sniff
from .open.unlock import Unlocked, unlock
from .read.pdf_words import open_pdf
from .read.sheet import read_grid


def stopped(outcome: str, stage_name: str, code: str, **fields) -> Result:
    return Result(outcome=outcome, diagnostics=Diagnostics(stage=stage_name, code=code), **fields)


def open_document(unlocked: Unlocked, sniffed: Sniffed) -> Document:
    with stage("read") as counts:
        if sniffed.format == "pdf":
            reader = open_pdf(unlocked.source)
            counts["pages"] = reader.page_count
            return Document("pdf", pages=reader)
        grid = read_grid(unlocked.source, sniffed.format or "")
        counts["rows"] = len(grid)
        counts["cols"] = len(grid[0]) if grid else 0
        return Document(sniffed.format or "", grid=grid)


def process(request: Request) -> Result:
    if os.stat(request.file_path).st_size > limits.MAX_FILE_BYTES:
        return stopped("unsupported", "open", "file_too_large")
    with stage("sniff") as counts:
        sniffed = sniff(request.file_path)
        counts["format"] = sniffed.format
    if sniffed.format is None:
        return stopped("unsupported", "open", "unsupported_format")
    try:
        with stage("unlock") as counts:
            unlocked = unlock(request.file_path, sniffed, request.passwords, request.decrypted_out)
            counts.update(encrypted=unlocked.encrypted, unlocked_with=unlocked.unlocked_with)
        if unlocked.locked:
            return stopped("locked", "open", "no_password_worked", format=sniffed.format,
                           encrypted=True)
        document = open_document(unlocked, sniffed)
    except OpenError as error:
        return stopped("unsupported", "open", error.code)
    except ReadError as error:
        return stopped("no_table", "read", error.code, format=sniffed.format)
    with stage("engine") as counts:
        result = engine.read_document(document)
        counts.update(outcome=result.outcome, statements=len(result.statements))
    if document.pages:
        document.pages.close()
    return dataclasses.replace(result, format=document.format, encrypted=unlocked.encrypted,
                               unlocked_with=unlocked.unlocked_with)


def seal_output() -> tuple[TextIO, TextIO]:
    """Keeps our own handles on stdout and stderr and points the usual ones at nothing: a library's
    message or warning can quote the file."""
    sys.stdout.flush()
    sys.stderr.flush()
    out = os.fdopen(os.dup(1), "w", encoding="utf-8", errors="replace")
    errors = os.fdopen(os.dup(2), "w", encoding="utf-8", errors="replace")
    nothing = os.open(os.devnull, os.O_WRONLY)
    os.dup2(nothing, 1)
    os.dup2(nothing, 2)
    os.close(nothing)
    return out, errors


def refuse_network() -> None:
    def refuse(event: str, _: tuple) -> None:
        if event.startswith("socket."):
            raise RuntimeError("the statement reader has no network use")

    sys.addaudithook(refuse)


def main() -> int:
    out, errors = seal_output()
    log.send_to(errors)
    refuse_network()
    limits.limit_cpu()
    try:
        request = Request.from_json(sys.stdin.buffer.read().decode("utf-8"))
    except (ValueError, KeyError, TypeError, AttributeError) as error:
        emit("bad_request", error=type(error).__name__)
        return 2
    try:
        result = process(request)
        text = result.to_json()
    except Exception as error:  # a traceback can quote the file: only the type is told
        emit("crash", error=type(error).__name__)
        return 1
    emit("done", outcome=result.outcome)
    out.write(text + "\n")
    out.flush()
    return 0


if __name__ == "__main__":
    sys.exit(main())
