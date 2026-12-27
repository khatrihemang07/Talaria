"""Transactions printed as cards and not as a table: the day above its month and year, the text beside
the day, the amount at the far right and Dr or Cr on the line below.

    22   CORNER SHOP DEMOTOWN IN                 ₹120.00
  Oct 26  Dr

Looked for only in a document where no table was found; the Checks still have to agree."""

from __future__ import annotations

from ..normalize.amounts import parse_money
from ..normalize.dates import parse_any
from ..read.lines import Line
from ..read.pdf_words import Word
from ..segment.rows import RawRow
from ..vocabulary import Vocabulary

BELOW = 28.0  # points from the day down to its month and direction
BESIDE = 9.0  # the text and the amount stand this close to the day's height
UNDER = 14.0  # the month stands under its day


def _middle(word: Word) -> float:
    return (word.y0 + word.y1) / 2


def _month(day: Word, words: list[Word], vocab: Vocabulary) -> tuple[str, Word] | None:
    """The date a day makes with the month and year under it, and the year's word."""
    centre = (day.x0 + day.x1) / 2
    under = [w for w in words if 0 < _middle(w) - _middle(day) < BELOW
             and abs((w.x0 + w.x1) / 2 - centre) < UNDER]
    for month in under:
        for year in under:
            if year.x0 > month.x0 and abs(_middle(year) - _middle(month)) < 2:
                text = f"{day.text} {month.text} {year.text}"
                if parse_any(text, vocab):
                    return text, year
    return None


def _row(day: Word, words: list[Word], page: int, vocab: Vocabulary) -> RawRow | None:
    found = _month(day, words, vocab)
    if found is None:
        return None
    date, year = found
    beside = sorted((w for w in words if abs(_middle(w) - _middle(day)) < BESIDE and w.x0 > day.x1),
                    key=lambda w: w.x0)
    marks = [m for m in vocab.currency_marks if m]
    amounts = [w for w in beside if any(m in w.text.lower() for m in marks) and parse_money(w.text, vocab)]
    if len(amounts) != 1:
        return None
    amount = amounts[0]
    suffixes = {*vocab.directions["debit_suffixes"], *vocab.directions["credit_suffixes"]}
    says = [w.text for w in words if w.text.lower() in suffixes and w.x0 > year.x1
            and abs(_middle(w) - _middle(year)) < 3]
    text = " ".join(w.text for w in beside if w.x1 < amount.x0)
    if len(says) != 1 or not text:
        return None
    return RawRow({"date": date, "amount": f"{amount.text.lstrip('+')} {says[0]}"}, text, page)


def stacked_rows(page_lines: list[list[Line]], vocab: Vocabulary) -> list[RawRow]:
    """Every such entry, in printed order."""
    rows = []
    for number, lines in enumerate(page_lines):
        words = [w for line in lines for w in line.words]
        days = [w for w in words if w.text.isdigit() and len(w.text) <= 2]
        entries = [_row(day, words, number, vocab) for day in sorted(days, key=_middle)]
        rows.extend(row for row in entries if row)
    return rows
