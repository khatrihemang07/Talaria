"""What a Statement's rows add up to, as a bank prints it: EMI plan rows are set aside."""

from __future__ import annotations

from dataclasses import dataclass, fields

from ..contract import Transaction
from ..normalize.roles import Role

COUNTED = (Role.ORDINARY, Role.CHARGE)  # installments and conversions are not in the bank's totals


@dataclass
class Tally:
    """Sums in paise over the rows a bank's printed totals can include."""

    debits: int = 0  # every debit the bank's totals can include: ordinary and charge rows
    credits: int = 0
    purchases: int = 0  # ordinary debits
    payments: int = 0  # ordinary credits
    row_charges: int = 0  # charge rows that are debits (taxes printed as rows)
    plan_interest_paise: int = 0  # printed apart from its installment, so no row; part of the charges

    @classmethod
    def of(cls, transactions: list[Transaction], roles: list[Role], plan_interest_paise: int = 0) -> Tally:
        """The tally of `transactions` and the Role of each; `plan_interest_paise` is what was set aside."""
        tally = cls(plan_interest_paise=plan_interest_paise)
        for transaction, role in zip(transactions, roles, strict=True):
            if role not in COUNTED:
                continue
            debit = transaction.direction == "debit"
            amount = transaction.amount_paise
            tally.debits += amount if debit else 0
            tally.credits += 0 if debit else amount
            if role is Role.CHARGE and debit:
                tally.row_charges += amount
            elif role is Role.ORDINARY:
                if debit:
                    tally.purchases += amount
                else:
                    tally.payments += amount
        return tally

    def __add__(self, other: Tally) -> Tally:
        """The tally of two sections of one bill."""
        return Tally(**{f.name: getattr(self, f.name) + getattr(other, f.name) for f in fields(self)})

    @property
    def charges(self) -> int | None:
        """The charges the rows account for, or None when no row carries any."""
        return (self.row_charges + self.plan_interest_paise) or None
