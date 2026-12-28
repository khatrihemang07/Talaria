"""What part a row plays in a card's EMI plan: decided from the row alone and the Statement's other rows."""

from __future__ import annotations

from enum import Enum

from ..locate.layout import ENTRY_FIELDS
from ..segment.rows import RawRow
from ..vocabulary import Vocabulary
from .amounts import parse_money


class Role(Enum):
    """The part a row plays in an EMI plan; every row outside a plan is ORDINARY."""

    ORDINARY = "ordinary"
    CHARGE = "charge"  # a tax or fee printed as a row of its own
    INSTALLMENT = "installment"  # one month of a plan: principal plus interest
    CONVERSION = "conversion"  # the purchase moving into the plan (a credit)
    PLAN_INTEREST = "plan_interest"  # the interest printed apart, already inside the installment


# The direction a role implies when the row prints none; ORDINARY rows say it themselves.
ROLE_DIRECTION: dict[Role, str | None] = {
    Role.ORDINARY: None, Role.CHARGE: "debit", Role.INSTALLMENT: "debit",
    Role.CONVERSION: "credit", Role.PLAN_INTEREST: "debit",
}


def _is_installment(raw: RawRow, vocab: Vocabulary) -> bool:
    return any((money := parse_money(raw.cells.get(field, ""), vocab)) and money.marker
               for field in ENTRY_FIELDS)


def _role(raw: RawRow, vocab: Vocabulary, has_plan: bool) -> Role:
    text = raw.description.strip().lower()
    if _is_installment(raw, vocab):
        return Role.INSTALLMENT
    if any(pattern.match(raw.description.strip()) for pattern in vocab.conversion_patterns):
        return Role.CONVERSION
    if text.startswith(vocab.charge_startswith):
        return Role.CHARGE
    if has_plan and text.startswith(vocab.plan_interest_startswith):
        return Role.PLAN_INTEREST
    return Role.ORDINARY


def assign_roles(rows: list[RawRow], vocab: Vocabulary) -> list[Role]:
    """A Role per row of one section, in order. Plan interest is only recognised beside an installment."""
    has_plan = any(_is_installment(raw, vocab) for raw in rows)
    return [_role(raw, vocab, has_plan) for raw in rows]
