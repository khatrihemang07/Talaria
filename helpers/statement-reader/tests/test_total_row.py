"""The line of totals under a table prints figures and no date; it is not a transaction."""

import pymupdf

from statement_reader.pdf_flow import read_pdf
from statement_reader.read.pdf_words import open_pdf

COLUMNS = (34, 120, 300, 390, 480)
ROWS = [("Date", "Description", "Withdrawal", "Deposit", "Balance"),
        ("01/03/2026", "CORNER SHOP", "100.00", "", "900.00"),
        ("02/03/2026", "PAPER MILL", "", "300.00", "1200.00"),
        ("03/03/2026", "BOOK STALL", "200.00", "", "1000.00"),
        ("", "TOTAL", "300.00", "300.00", "1000.00")]


def test_a_total_line_under_the_table_is_not_a_payment(tmp_path):
    document = pymupdf.open()
    page = document.new_page()
    page.insert_text((34, 40), "Example Bank Savings Account Statement")
    for n, row in enumerate(ROWS):
        for x, cell in zip(COLUMNS, row, strict=True):
            if cell:
                page.insert_text((x, 100 + 18 * n), cell)
    path = tmp_path / "statement.pdf"
    document.save(path)
    (statement,) = read_pdf(open_pdf(str(path))).statements
    assert [t.description for t in statement.transactions] == ["CORNER SHOP", "PAPER MILL", "BOOK STALL"]
    assert {c.name: c.outcome for c in statement.checks}["balance_chain"] == "passed"
