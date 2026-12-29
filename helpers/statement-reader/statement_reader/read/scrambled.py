"""Figures drawn in a font whose letters look like digits: what is seen as "1,217.00" is the text
"R,SRX.AA".

Such a font family draws a comma, a point and ten letters that follow one another, Z going on to A: the
first draws 1, the ninth 9 and the last 0. Its weights share the cipher, and each is embedded as a
subset holding only what it draws, so the key is read from the characters of all of them together, and
only when those fit a single run of ten. The bank also lays invisible figures underneath, and those are
not always the ones drawn, so they are never looked at. A figure that cannot be decoded is marked, so
that no other amount is taken in its place. Should a font ever break the rule, the Checks against the
printed totals fail and the file waits for the user."""

from __future__ import annotations

import re
from collections.abc import Sequence
from string import ascii_uppercase

import pymupdf

from ..vocabulary import Vocabulary

WORD = re.compile(r"(?P<figure>[A-Z][A-Z,]*\.[A-Z]{2})(?P<after>[A-Za-z]{0,2})")
SIGNS = "+-−–"
DIGITS = "1234567890"
WEIGHTS = re.compile(r"(?:[-_, ]+(?:thin|extra|ultra|semi|demi|light|regular|medium|book|roman|bold|black"
                     r"|heavy|italic|oblique)+)+$", re.IGNORECASE)

Keys = dict[str, dict[str, str]]  # font family -> letter -> digit


def family_of(font: str) -> str:
    """A font's name without its subset tag and its weight: what its weights have in common."""
    return WEIGHTS.sub("", font.split("+")[-1])


def _runs(alphabet: set[str]) -> list[list[str]]:
    """The runs of ten letters that hold every letter of `alphabet`; none for anything but capitals."""
    letters = alphabet - {",", ".", " "}
    if not letters or not letters <= set(ascii_uppercase):
        return []
    doubled = ascii_uppercase * 2
    runs = [list(doubled[start:start + len(DIGITS)]) for start in range(len(ascii_uppercase))]
    return [run for run in runs if letters <= set(run)]


def key_of(alphabet: set[str]) -> dict[str, str] | None:
    """The digit each letter draws, when these characters fit one run of letters only; else None."""
    runs = _runs(alphabet)
    return dict(zip(runs[0], DIGITS, strict=True)) if len(runs) == 1 else None


def _alphabets(document: pymupdf.Document) -> dict[str, list[set[str]]]:
    """The characters of each font of each family."""
    alphabets: dict[str, list[set[str]]] = {}
    seen: set[int] = set()
    for page in document:
        for xref, *_, name, _resource, _encoding in page.get_fonts():
            if xref in seen:
                continue
            seen.add(xref)
            try:
                data = document.extract_font(xref)[3]
                codes = pymupdf.Font(fontbuffer=data).valid_codepoints() if data else []
            except Exception:  # noqa: BLE001 - a font that cannot be opened draws no figures we know of
                continue
            alphabets.setdefault(family_of(name), []).append(set(map(chr, codes)))
    return alphabets


def find_keys(document: pymupdf.Document) -> Keys:
    """The keys of the document's font families that draw digits as letters. A family with a font that
    could be such a one, but whose letters together give no single key, has an empty key."""
    keys: Keys = {}
    for family, fonts in _alphabets(document).items():
        key = key_of(set().union(*fonts))
        if key or any(_runs(font) for font in fonts):
            keys[family] = key or {}
    return keys


def _figure(text: str, start: int, vocab: Vocabulary) -> str | None:
    """The drawn figure that starts at `start`, when the rest of the word is only what goes with a
    figure: a sign and a currency mark before it, a direction mark after it."""
    match = WORD.fullmatch(text, start)
    if not match or text[:start].strip(SIGNS).lower() not in ("", *vocab.currency_marks):
        return None
    if match["after"] and match["after"].lower() not in vocab.amount_suffixes:
        return None
    return match["figure"]


def unread(text: str, fonts: Sequence[str], keys: Keys, vocab: Vocabulary) -> bool:
    """Whether the word is a drawn figure that cannot be decoded. It has a figure's shape, and either a
    currency mark is stuck before it or its font draws figures: capitals such as "REF.NO" have neither."""
    if unscramble(text, fonts, keys, vocab) != text:
        return False
    for start in range(len(text)):
        if _figure(text, start, vocab):
            mark = text[:start].strip(SIGNS)  # _figure has made sure it is a currency mark, if anything
            if mark or family_of(fonts[start]) in keys:
                return True
    return False


def unscramble(text: str, fonts: Sequence[str], keys: Keys, vocab: Vocabulary) -> str:
    """What is seen where `text` is drawn, `fonts` naming the font of each of its characters."""
    families = [family_of(font) for font in fonts]
    start = next((i for i, c in enumerate(text) if c in ascii_uppercase and keys.get(families[i])), None)
    figure = None if start is None else _figure(text, start, vocab)
    if figure is None:
        return text
    end = start + len(figure)
    drawn = []
    for c, family in zip(figure, families[start:end], strict=True):
        key = keys.get(family)
        if not key or c not in {*key, ",", "."}:
            return text
        drawn.append(key.get(c, c))
    return text[:start] + "".join(drawn) + text[end:]
