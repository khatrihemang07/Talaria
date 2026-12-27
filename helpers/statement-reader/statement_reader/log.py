"""Structured stderr logs: stage names, counts and durations only (never content or secrets)."""

from __future__ import annotations

import json
import sys
import time
from collections.abc import Iterator
from contextlib import contextmanager
from typing import TextIO

_stream: TextIO | None = None  # None: stderr


def send_to(stream: TextIO) -> None:
    global _stream
    _stream = stream


def emit(event: str, **fields: int | str | bool | None) -> None:
    """One JSON line. Callers pass identifiers and counts, never entered values."""
    print(json.dumps({"event": event, **fields}), file=_stream or sys.stderr, flush=True)


@contextmanager
def stage(name: str) -> Iterator[dict]:
    """Time a pipeline stage; the body may add counts to the yielded dict."""
    counts: dict = {}
    started = time.perf_counter()
    try:
        yield counts
    finally:
        emit("stage", stage=name, duration_ms=round((time.perf_counter() - started) * 1000),
             **counts)
