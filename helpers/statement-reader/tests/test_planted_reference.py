import pytest

from tests.synthetic.data import planted_reference


@pytest.mark.parametrize("description,reference", [
    ("UPI/512345678986/DEMO NAME", "512345678986"),
    ("UPI/Asha Kuma/XX3210@examplebk/loan/Example Bank/664512345678/EXB0123456789abcdef0123456789abcd", "664512345678"),
    ("Asha Kuma UPI/Asha Kuma/9876543210@examplebk/loan/Example Bank/664512345678/AXI2468ace02468ace02468ace02468ace0/", "664512345678"),
    ("UPI/shopmarketplace/UPI/SAMPLE PAYMENTS/123456789012/DELE-asha kum", None),
    ("Payment received", None),
])
def test_the_planted_reference_follows_the_readers_shapes(description, reference):
    assert planted_reference(description) == reference
