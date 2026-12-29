import pymupdf
import pytest

from statement_reader.read.scrambled import family_of, find_keys, key_of, unread, unscramble
from statement_reader.vocabulary import load_vocabulary

SET = set("RSTUVWXYZA,.")
V = load_vocabulary()


def test_ten_letters_that_follow_one_another_draw_one_to_nine_and_then_nothing():
    key = key_of(SET)
    assert "".join(key[c] for c in "RSTUVWXYZA") == "1234567890"
    assert key_of(set("HIJKLMNOPQ,."))["H"] == "1"


@pytest.mark.parametrize("alphabet", ["ABCDEFGHIJKLMNOPQRSTUVWXYZ", "STUVWXYZA", "RSTUVWXYZB", "0123456789", ""])
def test_any_other_font_has_no_key(alphabet):
    assert key_of({*alphabet, ",", "."}) is None


KEYS = {"SetThree": key_of(SET)}


def seen(*parts):
    """What is seen of a word drawn in these (text, font) parts."""
    text = "".join(t for t, _ in parts)
    return unscramble(text, [font for t, font in parts for _ in t], KEYS, V)


def test_a_figure_is_read_as_it_is_seen_and_other_words_are_left_alone():
    assert seen(("R,SRX.AA", "SetThree")) == "1,217.00"
    assert seen(("SV.AA", "SetThree")) == "25.00"
    assert seen(("R,SRX.AA", "Plain")) == "R,SRX.AA"
    for word in ("STAR", "CR", "B.AA", "12.00"):
        assert seen((word, "SetThree")) == word


@pytest.mark.parametrize("mark", ["`", "₹", "Rs.", "INR", "-`", "`-", "+"])
def test_a_mark_from_another_font_before_the_figure_is_kept(mark):
    assert seen((mark, "Rupee"), ("R,SRX.AA", "SetThree")) == f"{mark}1,217.00"


@pytest.mark.parametrize("mark", ["Cr", "DR", "M"])
def test_a_direction_mark_after_the_figure_is_kept(mark):
    assert seen(("`", "Rupee"), ("SV.AA", "SetThree"), (mark, "Plain")) == f"`25.00{mark}"


def test_the_figure_alone_decides_and_every_character_of_it_must_be_of_such_a_font():
    for parts in ([("`", "SetThree"), ("SV.AA", "Plain")], [("SV", "Plain"), (".AA", "SetThree")],
                  [("NO.", "SetThree"), ("AA", "SetThree")], [("Ref", "Rupee"), ("SV.AA", "SetThree")]):
        assert seen(*parts) == "".join(t for t, _ in parts)


def test_an_ordinary_document_has_no_such_font():
    document = pymupdf.open()
    document.new_page().insert_text((50, 50), "RSTUVWXYZA 12.00")
    assert find_keys(document) == {}


def keys_of_fonts(monkeypatch, *fonts):
    """The keys of a document with these (name, letters) fonts."""

    class Page:
        def get_fonts(self):
            return [(n, "cff", "Type1", name, f"f{n}", "") for n, (name, _) in enumerate(fonts)]

    class Document(list):
        def extract_font(self, xref):
            return ("", "cff", "Type1", str(xref).encode())

    class Font:
        def __init__(self, fontbuffer):
            self.letters = fonts[int(fontbuffer)][1]

        def valid_codepoints(self):
            return [ord(c) for c in self.letters + ",."]

    monkeypatch.setattr(pymupdf, "Font", Font)
    return find_keys(Document([Page()]))


@pytest.mark.parametrize("name,family", [
    ("AAAAAA+Fig", "Fig"), ("Fig4_SemiBold", "Fig4"), ("Fig4_Bold,Bold", "Fig4"), ("Fig-BoldItalic", "Fig"),
    ("Fig Extra Light", "Fig"), ("Fig-Two", "Fig-Two"), ("Redbook", "Redbook"),
])
def test_a_family_is_a_fonts_name_without_its_subset_tag_and_weight(name, family):
    assert family_of(name) == family


def test_the_weights_of_a_family_share_the_key_their_letters_give_together(monkeypatch):
    keys = keys_of_fonts(monkeypatch, ("AAAAAA+Fig_SemiBold", "RSTUVW"), ("BBBBBB+Fig", "UVWXY"),
                         ("CCCCCC+Fig_Bold,Bold", "ZA"))
    assert keys == {"Fig": key_of(SET)}


def test_families_do_not_lend_each_other_letters(monkeypatch):
    assert keys_of_fonts(monkeypatch, ("Fig2", "RSTUV"), ("Fig4", "WXYZA")) == {"Fig2": {}, "Fig4": {}}


@pytest.mark.parametrize("letters", ["STUVWXYZA", "RSTUV"])
def test_letters_that_fit_several_runs_give_no_key(monkeypatch, letters):
    assert keys_of_fonts(monkeypatch, ("Fig", letters)) == {"Fig": {}}


def left_unread(*parts, keys=None):
    text = "".join(t for t, _ in parts)
    return unread(text, [font for t, font in parts for _ in t], {**KEYS, "Vague": {}, **(keys or {})}, V)


def test_a_figure_that_should_be_read_and_cannot_be_is_told_from_capitals():
    assert left_unread(("CD.EF", "Vague"))  # a font that draws figures, its key unknown
    assert left_unread(("`", "Rupee"), ("CD.EF", "Unopened"))  # money never precedes capitals
    assert left_unread(("Rs.", "Rupee"), ("C,DEF.GHCr", "Vague"))
    assert left_unread(("SV", "SetThree"), (".AA", "Plain"))
    for parts in ([("NO.OF", "Plain")], [("REF.NO", "Plain")], [("STAR", "Vague")], [("12.00", "Vague")],
                  [("`", "Rupee"), ("12.00", "Plain")]):
        assert not left_unread(*parts), parts
    assert not left_unread(("`", "Rupee"), ("SV.AA", "SetThree"))  # it is read


def test_letters_with_a_gap_that_fit_one_run_only_give_that_run(monkeypatch):
    assert keys_of_fonts(monkeypatch, ("Fig", "RSTUVXYZA")) == {"Fig": key_of(SET)}


@pytest.mark.parametrize("other", ["CDEFGHIJKL", "MN", "0123"])
def test_two_subsets_of_a_family_that_contradict_each_other_give_no_key(monkeypatch, other):
    assert keys_of_fonts(monkeypatch, ("AAAAAA+Fig", "RSTUVWXYZA"), ("BBBBBB+Fig_Bold", other)) == {"Fig": {}}


def test_a_font_of_ordinary_text_is_no_figure_font(monkeypatch):
    assert keys_of_fonts(monkeypatch, ("Text", "ABCDEFGHIJKLMNOPQRSTUVWXYZ"), ("Low", "abc")) == {}
