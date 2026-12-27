"""Which printed lines are row anchors: a date in the date column plus an amount."""

from __future__ import annotations

from ..locate.layout import DATE_FIELDS, ENTRY_FIELDS, MONEY_FIELDS, Layout
from ..normalize.amounts import parse_money
from ..normalize.dates import parse_any
from ..read.lines import Chunk, Line
from ..vocabulary import Vocabulary
from .cells import assign, split_at_columns, split_leading_date
from .pseudo import pseudo_kind

BODY_GAP = 6.0


def line_cells(line: Line, layout: Layout, vocab: Vocabulary) -> dict[str, list[Chunk]]:
    chunks = split_at_columns(split_leading_date(line.chunks(BODY_GAP), vocab), layout, vocab)
    return assign(chunks, layout, vocab)


def anchor_cells(line: Line, layout: Layout, vocab: Vocabulary) -> dict[str, list[Chunk]] | None:
    """The line's cells when it is a row anchor (date in the date column and an amount), else None."""
    date_column = layout.date_column
    placed = line_cells(line, layout, vocab)
    chunks = placed.get(date_column.field) if date_column else None
    if not chunks or not parse_any(chunks[0].text, vocab):
        return None
    if not any(parse_money(c.text, vocab) for f in MONEY_FIELDS for c in placed.get(f, [])):
        return None
    return placed


def description_text(placed: dict[str, list[Chunk]]) -> str:
    """The text printed in a row's description column."""
    return " ".join(c.text for c in placed.get("description", []))


def dateless_cells(line: Line, layout: Layout, vocab: Vocabulary) -> dict[str, list[Chunk]] | None:
    """The line's cells when it is a row that printed no date (a tax line under its charge): text, and
    a decimal amount in a debit, credit or amount column. Opening, closing and total lines are not rows."""
    placed = line_cells(line, layout, vocab)
    if any(placed.get(f) for f in DATE_FIELDS):
        return None
    text = description_text(placed).strip()
    if not text or pseudo_kind(text, vocab) or text.lower().startswith(vocab.rows["page_total_markers"]):
        return None
    if not any("." in c.text and parse_money(c.text, vocab) for f in ENTRY_FIELDS for c in placed.get(f, [])):
        return None
    return placed
