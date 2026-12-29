"""A TrueType font made by hand, holding only the characters asked for, as a PDF's subset does.

Every character is the same filled box, `ADVANCE` of a font size wide: a reader goes by the text and
by which characters a font holds, never by how they look."""

from __future__ import annotations

from struct import pack

UNITS = 1000
ADVANCE = 0.5  # of the font size


def _box() -> bytes:
    """One square contour of four points, its coordinates as differences from the point before."""
    header = pack(">hhhhh", 1, 50, 0, 450, 700)
    contour = pack(">HH", 3, 0) + bytes([1, 1, 1, 1])
    return header + contour + pack(">hhhh", 50, 400, 0, -400) + pack(">hhhh", 0, 0, 700, 0)


def _cmap(codes: list[int]) -> bytes:
    """Format 4 with one segment per character; glyph 0 is the missing one."""
    ends = [*codes, 0xFFFF]
    deltas = [(gid - code) % 0x10000 for gid, code in enumerate(codes, 1)] + [1]
    count = len(ends)
    selector = count.bit_length() - 1
    search = 2 * 2**selector
    body = (pack(">HHHH", 2 * count, search, selector, 2 * count - search)
            + pack(f">{count}H", *ends) + pack(">H", 0) + pack(f">{count}H", *ends)
            + pack(f">{count}H", *deltas) + pack(f">{count}H", *[0] * count))
    return pack(">HHHHI", 0, 1, 3, 1, 12) + pack(">HHH", 4, 6 + len(body), 0) + body


def _name(name: str) -> bytes:
    records, strings = b"", b""
    for ident in (1, 4, 6):  # family, full name, PostScript name
        text = name.encode("utf-16-be")
        records += pack(">HHHHHH", 3, 1, 0x409, ident, len(text), len(strings))
        strings += text
    return pack(">HHH", 0, 3, 6 + len(records)) + records + strings


def make_font(name: str, characters: set[str]) -> bytes:
    codes = sorted(map(ord, characters))
    glyphs = [_box() for _ in range(len(codes) + 1)]
    size, count = len(glyphs[0]), len(glyphs)
    advance = round(ADVANCE * UNITS)
    tables = {
        "cmap": _cmap(codes),
        "glyf": b"".join(glyphs),
        "head": pack(">IIIIHHqqhhhhHHhhh", 0x00010000, 0x00010000, 0, 0x5F0F3CF5, 3, UNITS, 0, 0,
                     0, 0, 450, 700, 0, 8, 2, 1, 0),
        "hhea": pack(">IhhhHhhhhhhhhhhhH", 0x00010000, 800, -200, 0, advance, 50, 0, 450, 1, 0, 0,
                     0, 0, 0, 0, 0, count),
        "hmtx": pack(">Hh", advance, 50) * count,
        "loca": b"".join(pack(">I", i * size) for i in range(count + 1)),
        "maxp": pack(">IHHHHHHHHHHHHHH", 0x00010000, count, 4, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0),
        "name": _name(name),
        "post": pack(">IIhhIIIII", 0x00030000, 0, -100, 50, 0, 0, 0, 0, 0),
    }
    selector = len(tables).bit_length() - 1
    search = 16 * 2**selector
    directory = pack(">IHHHH", 0x00010000, len(tables), search, selector, 16 * len(tables) - search)
    offset = len(directory) + 16 * len(tables)
    data = b""
    for tag, table in tables.items():
        padded = table + bytes(-len(table) % 4)
        directory += pack(">4sIII", tag.encode(), 0, offset + len(data), len(table))
        data += padded
    return directory + data
