"""A bill that prints a reversal as a debit while its totals count it as money back."""

import pymupdf

from statement_reader.pdf_flow import read_pdf
from statement_reader.read.pdf_words import open_pdf

ROWS = [("24/08/2026", "CORNER SHOP", "CREDIT", "20.00"), ("24/08/2026", "PAPER MILL", "CREDIT", "20.00"),
        ("24/08/2026", "CORNER SHOP", "DEBIT", "20.00"), ("26/08/2026", "REVERSAL-CORNER SHOP", "DEBIT", "20.00")]


def bill(tmp_path, debits, credits):
    document = pymupdf.open()
    page = document.new_page()
    head = ["Example Bank Credit Card Statement", "Statement Period : 19 Aug, 2026 to 18 Sep, 2026",
            "Card Number xxxx xxxx xxxx 1234", "Opening Balance 0.00", f"Payment / Credits {credits}",
            f"Purchases / Debits {debits}", "Closing Balance 0.00"]
    for n, line in enumerate(head):
        page.insert_text((34, 40 + 20 * n), line)
    for x, title in ((34, "Date"), (150, "Description"), (330, "Type"), (450, "Amount")):
        page.insert_text((x, 220), title)
    for n, row in enumerate(ROWS):
        for x, cell in zip((34, 150, 330, 450), row, strict=True):
            page.insert_text((x, 245 + 20 * n), cell)
    path = tmp_path / "bill.pdf"
    document.save(path)
    (statement,) = read_pdf(open_pdf(str(path))).statements
    return ([t.direction for t in statement.transactions],
            {c.name: c.outcome for c in statement.checks}["summary_totals"])


def test_a_reversal_is_money_back_when_only_that_makes_the_totals_agree(tmp_path):
    assert bill(tmp_path, debits="20.00", credits="60.00") == (["credit", "credit", "debit", "credit"], "passed")


def test_a_reversal_stays_as_printed_when_the_totals_agree_with_it(tmp_path):
    assert bill(tmp_path, debits="40.00", credits="40.00") == (["credit", "credit", "debit", "debit"], "passed")


def test_a_reversal_stays_as_printed_when_turning_it_would_not_settle_the_totals(tmp_path):
    assert bill(tmp_path, debits="90.00", credits="60.00") == (["credit", "credit", "debit", "debit"], "failed")
