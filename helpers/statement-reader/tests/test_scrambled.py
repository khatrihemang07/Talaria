import pymupdf
import pytest

from statement_reader.read.scrambled import find_keys, key_of, unscramble

SET = set("RSTUVWXYZA,.")


def test_ten_letters_that_follow_one_another_draw_one_to_nine_and_then_nothing():
    key = key_of(SET)
    assert "".join(key[c] for c in "RSTUVWXYZA") == "1234567890"
    assert key_of(set("HIJKLMNOPQ,."))["H"] == "1"


@pytest.mark.parametrize("alphabet", ["ABCDEFGHIJKLMNOPQRSTUVWXYZ", "RSTUVWXYA", "RSTUVWXYZB", "0123456789", ""])
def test_any_other_font_has_no_key(alphabet):
    assert key_of({*alphabet, ",", "."}) is None


def test_a_figure_is_read_as_it_is_seen_and_other_words_are_left_alone():
    keys = {"SetThree": key_of(SET)}
    assert unscramble("R,SRX.AA", "SetThree", keys) == "1,217.00"
    assert unscramble("SV.AA", "SetThree", keys) == "25.00"
    assert unscramble("R,SRX.AA", "Plain", keys) == "R,SRX.AA"
    for word in ("STAR", "CR", "B.AA", "12.00"):
        assert unscramble(word, "SetThree", keys) == word


def test_an_ordinary_document_has_no_such_font():
    document = pymupdf.open()
    document.new_page().insert_text((50, 50), "RSTUVWXYZA 12.00")
    assert find_keys(document) == {}
