"""A card bill whose figures are drawn in fonts whose letters look like digits, over invisible figures
that are wrong."""

from __future__ import annotations

from datetime import date
from pathlib import Path

from .built import Built, expected_statements, statement
from .data import Row, indian
from .draw import Pdf, text_width
from .fontmaker import ADVANCE, make_font

ISSUER = "Example Bank"
MASK = "4000XXXXXXXX5555"
SIZE = 8
RUPEE = "DemoRupee"
SUMMARY, TOTAL = "DemoSet2", "DemoSet2_Bold,Bold"  # two weights of one family
MOST, SOME, FEW = "DemoSet4_SemiBold", "DemoSet4", "DemoSet4_Bold,Bold"  # and of another
CIPHERS = {"DemoSet2": "HIJKLMNOPQ", "DemoSet4": "RSTUVWXYZA"}  # the letters that draw 1..9 and 0
PREVIOUS, MINIMUM, LIMIT = 4_567_890, 29_000, 20_000_000
TERMS_AMOUNT = 999_900  # in the terms, beside the same words as the bill's total


def _letters(font: str, figure: str) -> str:
    return figure.translate(str.maketrans("1234567890", CIPHERS[font.split("_")[0]]))


def _wrong(figure: str) -> str:
    return figure.translate(str.maketrans("1234567890", "7081295634"))


def drawn_figures_card(out: Path, clash: bool = False) -> Built:
    """(q) Every amount and summary figure is drawn: the rupee sign from a font of its own, stuck to
    the figure; each weight a font of its own holding only what it draws; no weight of the rows' family
    but one holding all ten letters; "Date1" over the dates; and a page of terms with another amount.
    With `clash`, one more weight of the summary's family contradicts the others, so it has no key."""
    rows = [
        (Row(date(2026, 3, 5), "PAYMENT RECEIVED 000TEST123", credit=PREVIOUS), MOST),
        (Row(date(2026, 3, 8), "DEMO ELECTRONICS TESTVILLE", debit=231_700), MOST),
        (Row(date(2026, 3, 12), "ACME GROCERS TESTVILLE", debit=83_025), SOME),
        (Row(date(2026, 3, 18), "SAMPLE PHARMACY TESTVILLE", debit=24_950), SOME),
        (Row(date(2026, 3, 21), "TEST BOOKS TESTVILLE", debit=96_700), SOME),
        (Row(date(2026, 3, 24), "NOVA MART TESTVILLE", debit=124_950), FEW),
    ]
    purchases = sum(r.debit for r, _ in rows)
    closing = PREVIOUS - PREVIOUS + purchases

    drawn: list[tuple[float, float, str, str, bool]] = []  # x, baseline, font, figure, has a mark
    for x, y, paise, font, mark in [(40, 146, PREVIOUS, SUMMARY, True), (180, 146, purchases, SUMMARY, True),
                                    (320, 146, PREVIOUS, SUMMARY, True), (460, 146, closing, TOTAL, True),
                                    (40, 191, MINIMUM, TOTAL, True), (180, 191, LIMIT, SUMMARY, True)]:
        drawn.append((x, y, font, indian(paise), mark))
    serials = {}
    for n, (row, font) in enumerate(rows):
        figure = indian(row.debit or row.credit)
        drawn.append((500 - len(figure) * ADVANCE * SIZE, 248 + 14 * n, font, figure, False))
        serials[n] = {"source_id": f"90000000{n:02d}"}
    words = [(font, _letters(font, figure)) for _, _, font, figure, _ in drawn]
    if clash:
        words.append(("DemoSet2_Light", "BC.DE"))
    fonts = sorted({font for font, _ in words} | {RUPEE})
    data = {font: make_font(font, {c for f, word in words if f == font for c in word} or {"`"})
            for font in fonts}

    pdf = Pdf()

    def draw(x: float, y: float, font: str, word: str) -> None:
        name = f"F{fonts.index(font)}"
        pdf.page.insert_font(fontname=name, fontbuffer=data[font])
        pdf.page.insert_text((x, y), word, fontname=name, fontsize=SIZE)

    pdf.new_page()
    pdf.text(40, 60, ISSUER, 12, bold=True)
    pdf.text(40, 76, "CREDIT CARD STATEMENT")
    pdf.text(40, 90, f"Card Number {MASK}")
    pdf.text(40, 102, "Statement Period : March 01, 2026 to March 31, 2026")
    for i, label in enumerate(["Previous Balance", "Purchases / Charges", "Payments / Credits",
                               "Total Amount Due"]):
        pdf.text(40 + i * 140, 130, label, 7)
    pdf.text(40, 175, "Minimum Amount Due", 7)
    pdf.text(180, 175, "Credit Limit", 7)
    pdf.text(40, 230, "Date1", bold=True)
    pdf.text(100, 230, "SerNo.", bold=True)
    pdf.text(170, 230, "Transaction Details", bold=True)
    pdf.text(500, 230, "Amount (in`)", bold=True, right=True)
    for n, (row, _) in enumerate(rows):
        pdf.text(40, 248 + 14 * n, row.date.strftime("%d/%m/%Y"))
        pdf.text(100, 248 + 14 * n, serials[n]["source_id"])
        pdf.text(170, 248 + 14 * n, row.description)
        if row.credit:
            pdf.text(504, 248 + 14 * n, "CR")
    for x, y, font, figure, mark in drawn:
        width = text_width(_wrong(figure), SIZE)
        pdf.text(x if mark else 500 - width, y, _wrong(figure), SIZE, invisible=True)
        if mark:
            draw(x, y, RUPEE, "`")
        draw(x + (ADVANCE * SIZE if mark else 0), y, font, _letters(font, figure))
        pdf.words += 1  # the mark and its figure are one word

    pdf.new_page()
    pdf.text(40, 80, "Important Information", bold=True)
    pdf.text(40, 100, "Total Amount Due")
    pdf.text(200, 100, f"` {indian(TERMS_AMOUNT)}")
    pdf.text(40, 120, "An invented example of how interest is charged when only a part is paid.")
    if clash:
        draw(40, 140, "DemoSet2_Light", "BC.DE")
        pdf.words += 1
    pdf.save(out / "drawn_figures_card.pdf")

    planted = [row for row, _ in rows]
    stmt = statement(ISSUER, "credit_card", MASK, (date(2026, 3, 1), date(2026, 3, 31)), planted,
                     serials, opening_paise=PREVIOUS, closing_paise=closing,
                     total_debit_paise=purchases, total_credit_paise=PREVIOUS)
    return Built("drawn_figures_card.pdf", expected_statements([stmt]),
                 {"format": "pdf", "pages": 2, "words": pdf.words})
