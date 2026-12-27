"""Card bills that print no table: one on which nothing happened, and one with its entries as cards."""

import pymupdf

from statement_reader.pdf_flow import read_pdf
from statement_reader.read.pdf_words import open_pdf

LINES = ["Example Bank Credit Card Statement", "Statement Period : 19 Sep, 2026 to 18 Oct, 2026",
         "Card Number xxxx xxxx xxxx 1234", "Opening Balance 0.00", "Payment / Credits 0.00",
         "Purchases / Debits {debits}", "Finance Charges 0.00", "Closing Balance 0.00"]


def bill(tmp_path, debits="0.00", lines=LINES):
    document = pymupdf.open()
    page = document.new_page()
    for n, line in enumerate(lines):
        page.insert_text((50, 60 + 24 * n), line.format(debits=debits))
    path = tmp_path / "bill.pdf"
    document.save(path)
    return read_pdf(open_pdf(str(path)))


def test_it_is_a_statement_without_transactions_that_adds_up(tmp_path):
    result = bill(tmp_path)
    assert result.outcome == "read"
    (statement,) = result.statements
    assert statement.transactions == []
    assert (statement.period.start, statement.period.end) == ("2026-09-19", "2026-10-18")
    assert {c.name: c.outcome for c in statement.checks}["summary_totals"] == "passed"


def test_with_a_total_and_no_table_it_stays_unread(tmp_path):
    assert bill(tmp_path, debits="250.00").outcome == "no_table"


def test_with_a_charge_or_a_balance_that_moved_it_stays_unread(tmp_path):
    moved = [line.replace("Closing Balance 0.00", "Closing Balance 35.00") for line in LINES]
    charged = [line.replace("Finance Charges 0.00", "Finance Charges 35.00") for line in moved]
    assert bill(tmp_path, lines=moved).outcome == "no_table"
    assert bill(tmp_path, lines=charged).outcome == "no_table"
    silent = [line for line in LINES if "Balance" not in line]
    assert bill(tmp_path, lines=silent).outcome == "no_table"


def test_without_its_card_or_period_it_stays_unread(tmp_path):
    assert bill(tmp_path, lines=[line for line in LINES if "Period" not in line]).outcome == "no_table"
    assert bill(tmp_path, lines=[line for line in LINES if "Card Number" not in line]).outcome == "no_table"


def stacked(tmp_path, spends="370.00", mark="Dr", only=None):
    document = pymupdf.open()
    page = document.new_page()
    for n, text in enumerate(["Example Bank", "Credit Card Statement",
                              "Statement for your credit card ending with 1234 (23 Dec - 22 Jan 2026)"]):
        page.insert_text((34, 40 + 20 * n), text)
    figures = [("Opening balance", "Rs.0.00"), ("Total spends", f"Rs.{spends}"),
               ("Payments & Refunds", "Rs.0.00"), ("Total amount due", f"Rs.{spends}")]
    for n, (label, figure) in enumerate(f for f in figures if only is None or f[0] in only):
        page.insert_text((300, 120 + 20 * n), label)
        page.insert_text((480, 120 + 20 * n), figure)
    for n, (day, text, amount) in enumerate([("30", "CORNER SHOP DEMOTOWN", "Rs.120.00"),
                                             ("2", "BOOKS 24 DEMOTOWN", "Rs.250.00")]):
        top = 400 + 50 * n
        page.insert_text((40, top + 4), day, fontsize=9)
        page.insert_text((70, top), text, fontsize=9)
        page.insert_text((500, top + 4), amount, fontsize=9)
        page.insert_text((33, top + 20), ["Dec 25", "Jan 26"][n], fontsize=7)
        page.insert_text((74, top + 20), mark, fontsize=7)
    path = tmp_path / "stacked.pdf"
    document.save(path)
    return read_pdf(open_pdf(str(path)))


def test_entries_printed_as_cards_are_transactions(tmp_path):
    (statement,) = stacked(tmp_path).statements
    assert [(t.date, t.description, t.amount_paise, t.direction) for t in statement.transactions] == [
        ("2025-12-30", "CORNER SHOP DEMOTOWN", 12000, "debit"),
        ("2026-01-02", "BOOKS 24 DEMOTOWN", 25000, "debit")]
    assert (statement.period.start, statement.period.end) == ("2025-12-23", "2026-01-22")
    assert statement.account.mask == "XXXX1234"


def test_entries_that_do_not_agree_with_the_totals_are_not_taken(tmp_path):
    assert stacked(tmp_path, spends="999.00").outcome == "no_table"
    assert stacked(tmp_path, mark="").outcome == "no_table"


def test_entries_are_not_taken_where_what_went_out_is_not_checked(tmp_path):
    assert stacked(tmp_path, only=("Payments & Refunds",)).outcome == "no_table"
