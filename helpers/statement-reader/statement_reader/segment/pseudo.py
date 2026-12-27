"""Opening and closing balance rows: they carry figures but are not Transactions."""

from __future__ import annotations

from ..vocabulary import Vocabulary

OPENING, CLOSING = "opening", "closing"


def pseudo_kind(description: str, vocab: Vocabulary) -> str | None:
    """OPENING or CLOSING when the description names a balance row, else None."""
    text = description.strip().lower()
    if text.startswith(vocab.rows["opening_markers"]):
        return OPENING
    return CLOSING if text.startswith(vocab.rows["closing_markers"]) else None
