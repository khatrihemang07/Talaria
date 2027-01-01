import pytest

from statement_reader.read.sheet import read_csv
from statement_reader.sheet_flow import read_sheet


@pytest.mark.parametrize("heading", ["UTR", "UPI Ref No"])
def test_a_payment_app_export_is_known_by_either_name_of_its_upi_reference_column(tmp_path, heading):
    path = tmp_path / "export.csv"
    path.write_text(
        "Transaction Statement for 9000000000\n"
        "\n"
        f"Date,Time,Transaction Details,Transaction ID,{heading},Transaction Type,Credit/debit instrument,Amount\n"
        '"Sept 19, 2026",11:20 am,Paid to FAKE SHOP,T0001,512345678952,DEBIT,Paid by XXXXXX0123,650\n'
    )

    result = read_sheet(read_csv(str(path)))

    assert (result.outcome, result.kind) == ("read", "payment_history")
    (section,) = result.statements
    (txn,) = section.transactions
    assert (section.account.mask, txn.amount_paise, txn.direction) == ("XXXXXX0123", 65000, "debit")
    assert (txn.reference, txn.source_id) == ("512345678952", "T0001")
