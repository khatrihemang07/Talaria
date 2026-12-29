"""Every synthetic fixture reads back to exactly the Transactions planted in it."""

import json

import pytest

from statement_reader.cli import process
from statement_reader.contract import Request

from .conftest import FILES, MANIFEST
from .synthetic.layouts_drawn import drawn_figures_card

PASSWORDS = ["synth1234", "xlsx2026"]
NAMES = sorted(MANIFEST)


def read(name: str) -> dict:
    result = process(Request(file_path=str(FILES / name), passwords=PASSWORDS))
    return json.loads(result.to_json())


@pytest.mark.parametrize("name", NAMES)
def test_the_fixture_reads_to_the_planted_transactions(name):
    expected = json.loads((FILES / "expected" / f"{name.rsplit('.', 1)[0]}.json").read_text())
    got = read(name)
    assert got["outcome"] == expected["outcome"] and got["kind"] == expected["kind"], got["diagnostics"]
    assert len(got["statements"]) == len(expected.get("statements", []))
    for want, have in zip(expected.get("statements", []), got["statements"], strict=True):
        assert have["account"] == want["account"]
        assert have["period"] == want["period"]
        assert have["summary"] == want["summary"]
        assert have["transactions"] == want["transactions"]


def test_each_card_of_a_bill_is_its_own_statement_with_bill_scope_totals():
    got = read("multi_card_bill.pdf")
    first, second = got["statements"]
    assert [first["account"]["mask"], second["account"]["mask"]] == ["4000XXXXXXXX1111", "4000XXXXXXXX2222"]
    for statement in got["statements"]:
        checks = {c["name"]: c for c in statement["checks"]}
        assert checks["summary_totals"]["outcome"] == "passed"
        assert checks["summary_totals"]["detail"]["scope"] == "bill"
        assert "scope" not in checks["balance_chain"]["detail"]


def test_a_consolidated_statement_keeps_its_checks_per_account():
    for statement in read("consolidated.pdf")["statements"]:
        assert all("scope" not in c["detail"] for c in statement["checks"])


def test_drawn_figures_are_read_as_seen_and_reconcile():
    (statement,) = read("drawn_figures_card.pdf")["statements"]
    assert {c["name"]: c["outcome"] for c in statement["checks"]}["summary_totals"] == "passed"


def test_a_total_that_cannot_be_decoded_is_not_taken_from_the_terms(tmp_path):
    drawn_figures_card(tmp_path, clash=True)
    result = process(Request(file_path=str(tmp_path / "drawn_figures_card.pdf")))
    (statement,) = json.loads(result.to_json())["statements"]
    assert statement["summary"]["closing_paise"] is None and statement["summary"]["opening_paise"] is None
    assert len(statement["transactions"]) == 6


def test_a_card_emi_plan_reads_as_what_you_pay_and_reconciles_with_the_printed_totals():
    got = read("card_emi_plan.pdf")
    (statement,) = got["statements"]
    rows = [(t["date"], t["direction"], t["amount_paise"], t["description"]) for t in statement["transactions"]]
    assert ("2026-03-15", "debit", 1_050_000, "FP EMI 01/03(EXCL TAX 90.00)") in rows
    assert ("2026-03-15", "debit", 9_000, "IGST DB @ 18.00%") in rows
    assert ("2026-03-18", "credit", 3_000_000, "TRANSFER TO MERCHANT EMI") in rows
    assert not any("INTEREST" in description for *_, description in rows)
    checks = {c["name"]: c["outcome"] for c in statement["checks"]}
    assert checks["summary_totals"] == "passed"
