import pytest

from statement_reader.normalize.references import find_reference
from statement_reader.vocabulary import load_vocabulary

V = load_vocabulary()


@pytest.mark.parametrize("description,reference", [
    ("UPI/DR/512345678986/DEMO GRO/EXBK/xyautopay./India", "512345678986"),
    ("UPI-512345679003-PINE TRE E FUELS IN", "512345679003"),
    ("FAKE PERSON 1 UPI/600000000000/NA/fake0@exb/Example Bank", "600000000000"),
    ("NEFT*KKBK0000123*CMS5123456789131*Fakeship Limit", "CMS5123456789131"),
    ("IMPS/412345678901/x", "412345678901"),
    # A savings: the RRN sits in the slot after the bank, then the txn id.
    ("Test Person Example UPI/Asha Kuma/9876543210@examplebk/loan/Example Bank/618312345678/AXI2468ace02468ace02468ace02468ace0/", "618312345678"),
    ("UPI/Asha Kuma/XX3210@examplebk/loan/Example Bank/664512345678/EXB0123456789abcdef0123456789abcd", "664512345678"),
    ("Asha Kuma UPI/Asha Kuma/9876543210@examplebk/loan/Example Bank/664512345678/EXB0123456789abcdef0123456789abcd", "664512345678"),
])
def test_a_upi_neft_or_imps_reference_is_found_in_the_description(description, reference):
    assert find_reference(description, V) == reference


@pytest.mark.parametrize("description", ["ATM WDL ATM CASH 7844", "Payment received", "", "UPI/12345/short"])
def test_a_description_without_a_reference_gives_none(description):
    assert find_reference(description, V) is None


@pytest.mark.parametrize("description", [
    # P2M: no RRN, only the app's transaction id (a number here must not be taken for one).
    "UPI/shopmarketplace/UPI/SAMPLE PAYMENTS/123456789012/DELE-asha kum",
    "UPI/XX0001@examplebk/UPI/EXBK BANK LTD/EXBfeedfacecafebeef0123456789abcd/DELE-asha kum",
    "UPI LITE UPL/777700000001/litewallet topup/0100810200000001 5555000011112222333/Example Bank/PTMabcdef0123456789",
])
def test_shapes_without_an_rrn_give_none_or_no_wrong_number(description):
    assert find_reference(description, V) in (None, "777700000001")
