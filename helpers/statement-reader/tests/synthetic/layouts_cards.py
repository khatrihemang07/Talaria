"""Card layouts with EMI plans: installments, the plan's conversion and a dateless tax line."""

from __future__ import annotations

from datetime import date
from pathlib import Path

from .built import Built, expected_statements, statement
from .data import Row, indian
from .draw import Pdf

ISSUER = "Example Bank"
PREVIOUS = 500_000
CHARGE_TAX = 9_000  # tax on the plan's interest, printed on a line of its own with no date


def card_emi_plan(out: Path) -> Built:
    """(j) A card bill whose purchase moved into a 3-month EMI plan: the installment (M) and its
    interest are one month's payment, the move is a credit, and the tax line has no date."""
    rows = [
        Row(date(2026, 3, 5), "PAYMENT RECEIVED 000TEST123", credit=200_000),
        Row(date(2026, 3, 15), "FP EMI 01/03(EXCL TAX 90.00)", debit=1_050_000),
        Row(date(2026, 3, 15), "IGST DB @ 18.00%", debit=CHARGE_TAX),
        Row(date(2026, 3, 10), "DEMO ELECTRONICS TESTVILLE", debit=3_000_000),
        Row(date(2026, 3, 12), "ACME GROCERS TESTVILLE", debit=150_000),
        Row(date(2026, 3, 18), "TRANSFER TO MERCHANT EMI", credit=3_000_000),
        Row(date(2026, 3, 20), "SAMPLE PHARMACY TESTVILLE", debit=80_000),
    ]
    interest = 50_000  # printed as a row of its own, but already inside the installment
    purchases, payments = 3_230_000, 200_000
    closing = PREVIOUS - payments + purchases + interest + CHARGE_TAX
    pdf = Pdf()
    pdf.new_page()
    pdf.text(40, 60, ISSUER, 12, bold=True)
    pdf.text(40, 76, "CREDIT CARD STATEMENT")
    pdf.text(40, 90, "Card Number 4000XXXXXXXX4444")
    pdf.text(40, 102, "Statement Period : March 01, 2026 to March 31, 2026")
    summary = [("Previous Balance", PREVIOUS), ("Payments", payments), ("Purchases", purchases),
               ("Fee, Taxes & Interest Charges", interest + CHARGE_TAX), ("Total Outstanding", closing)]
    for i, (label, value) in enumerate(summary):
        pdf.text(40 + i * 112, 130, label, 7)
        pdf.text(40 + i * 112, 146, indian(value))
    pdf.text(40, 200, "Date", bold=True)
    pdf.text(120, 200, "Transaction Details", bold=True)
    pdf.text(500, 200, "Amount ( ` )", bold=True, right=True)
    y = 218
    for row in rows[:3]:
        _print_row(pdf, y, row, "M" if row.description.startswith("FP EMI") else None)
        y += 14
        if row.description.startswith("FP EMI"):
            _print_row(pdf, y, Row(row.date, "INTEREST ON EMI", debit=interest))
            y += 14
    pdf.text(120, y, "TRANSACTIONS FOR SAMPLE PERSON")
    y += 14
    for row in rows[3:]:
        _print_row(pdf, y, row)
        y += 14
    pdf.text(40, y + 12, "# International Spends")
    pdf.save(out / "card_emi_plan.pdf")
    for row in rows:
        row.balance = None
    stmt = statement(ISSUER, "credit_card", "4000XXXXXXXX4444",
                     (date(2026, 3, 1), date(2026, 3, 31)), rows, opening_paise=PREVIOUS,
                     closing_paise=closing, total_debit_paise=purchases, total_credit_paise=payments)
    return Built("card_emi_plan.pdf", expected_statements([stmt]),
                 {"format": "pdf", "pages": 1, "words": pdf.words})


def _print_row(pdf: Pdf, y: float, row: Row, marker: str | None = None) -> None:
    """One printed line: the date (none for the tax line), text, amount and its suffix."""
    dated = not row.description.startswith("IGST")
    if dated:
        pdf.text(40, y, row.date.strftime("%d %b %y"))
    pdf.text(120, y, row.description)
    paise = row.debit or row.credit
    pdf.text(500, y, indian(paise), right=True)
    suffix = marker or ("C" if row.credit and "TRANSFER" not in row.description else
                        "D" if row.debit else None)
    if suffix:
        pdf.text(508, y, suffix)
