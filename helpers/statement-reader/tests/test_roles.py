from statement_reader.normalize.roles import ROLE_DIRECTION, Role, assign_roles
from statement_reader.segment.rows import RawRow
from statement_reader.vocabulary import load_vocabulary

V = load_vocabulary()


def row(description, amount="10.00 D"):
    return RawRow({"date": "01/03/2026", "amount": amount}, description, 0)


def test_a_row_with_an_installment_mark_is_an_installment():
    assert assign_roles([row("FP EMI 01/03", "28,171.97 M")], V) == [Role.INSTALLMENT]


def test_the_move_of_a_purchase_into_a_plan_is_a_conversion_and_reads_as_a_credit():
    roles = assign_roles([row("TRANSFER TO MERCHANT EMI", "823.25"), row("TRANSFER TO JOHN", "5.00 D")], V)
    assert roles == [Role.CONVERSION, Role.ORDINARY]
    assert ROLE_DIRECTION[Role.CONVERSION] == "credit"


def test_tax_rows_are_charges_and_read_as_debits():
    assert assign_roles([row("IGST DB @ 18.00%"), row("CGST 9%")], V) == [Role.CHARGE, Role.CHARGE]
    assert ROLE_DIRECTION[Role.CHARGE] == "debit"


def test_plan_interest_is_set_aside_only_when_the_statement_has_an_installment():
    with_plan = [row("FP EMI 01/03", "100.00 M"), row("INTEREST ON EMI", "5.00 D")]
    assert assign_roles(with_plan, V) == [Role.INSTALLMENT, Role.PLAN_INTEREST]
    assert assign_roles([row("INTEREST ON EMI", "5.00 D")], V) == [Role.ORDINARY]


def test_everything_else_is_ordinary_and_gives_no_direction_hint():
    assert assign_roles([row("ACME GROCERS")], V) == [Role.ORDINARY]
    assert ROLE_DIRECTION[Role.ORDINARY] is None


def test_an_installment_mark_in_a_debit_or_credit_column_counts_too():
    marked = RawRow({"debit": "100.00 M"}, "FP EMI 02/03", 0)
    assert assign_roles([marked], V) == [Role.INSTALLMENT]


def test_fees_a_bank_counts_with_its_charges_are_charges_too():
    fees = ["MERCHANT EMI PROC FEE (EXCL TAX 1.80)", "MEMI-INT DEBIT 1STEMI (EXCL TAX 1.80)",
            "FORGN CURR MARKUP DB (EXCL TAX 1.80)"]
    assert assign_roles([row(text) for text in fees], V) == [Role.CHARGE] * 3
    assert assign_roles([row("MERCHANT OF FEATHERS")], V) == [Role.ORDINARY]
