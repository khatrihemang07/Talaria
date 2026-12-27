"""Figures drawn in a font whose letters look like digits: what is seen as "1,217.00" is the text
"R,SRX.AA".

Such a font holds a comma, a point and ten letters that follow one another, Z going on to A: the first
draws 1, the ninth 9 and the last 0. The key is read from the font alone. The bank also lays invisible
figures underneath, and those are not always the ones drawn, so they are never looked at. Should a
font ever break the rule, the Checks against the printed totals fail and the file waits for the user."""

from __future__ import annotations

import re
from string import ascii_uppercase

import pymupdf

DRAWN = re.compile(r"[A-Z][A-Z,]*\.[A-Z]{2}")
DIGITS = "1234567890"

Keys = dict[str, dict[str, str]]  # font -> letter -> digit


def key_of(alphabet: set[str]) -> dict[str, str] | None:
    """The digit each letter draws, for a font with these characters; None for any other font."""
    letters = alphabet - {",", ".", " "}
    if len(letters) != len(DIGITS) or not letters <= set(ascii_uppercase):
        return None
    for start in range(len(ascii_uppercase)):
        run = [ascii_uppercase[(start + n) % len(ascii_uppercase)] for n in range(len(DIGITS))]
        if set(run) == letters:
            return dict(zip(run, DIGITS, strict=True))
    return None


def find_keys(document: pymupdf.Document) -> Keys:
    """The keys of the document's fonts that draw digits as letters."""
    keys: Keys = {}
    clashed: set[str] = set()
    seen: set[int] = set()
    for page in document:
        for xref, *_, name, _resource, _encoding in page.get_fonts():
            if xref in seen:
                continue
            seen.add(xref)
            try:
                data = document.extract_font(xref)[3]
                font = pymupdf.Font(fontbuffer=data) if data else None
                key = key_of({chr(code) for code in font.valid_codepoints()}) if font else None
            except Exception:  # noqa: BLE001 - a font that cannot be opened draws no figures we know of
                key = None
            if not key:
                continue
            # Text is told by the font's name alone: two subsets that differ cannot be told apart.
            base = name.split("+")[-1]
            if keys.setdefault(base, key) != key:
                clashed.add(base)
    return {base: key for base, key in keys.items() if base not in clashed}


def unscramble(text: str, font: str, keys: Keys) -> str:
    """What is seen where `text` is drawn in `font`."""
    key = keys.get(font)
    if not key or not DRAWN.fullmatch(text) or not set(text) <= {*key, ",", "."}:
        return text
    return "".join(key.get(c, c) for c in text)
