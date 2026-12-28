"""The Checks of a Statement: does it agree with itself and with what it printed?"""

from __future__ import annotations

from itertools import zip_longest

from ..contract import Check, Scope, Summary, Transaction
from .tally import Tally

ROUNDING_TOLERANCE = 99  # paise: some issuers print the closing balance in whole rupees


def _step(transaction: Transaction, inverted: bool) -> int:
    credit = transaction.direction == "credit"
    return transaction.amount_paise * (1 if credit != inverted else -1)


def chain_breaks(transactions: list[Transaction], opening: int | None,
                 inverted: bool) -> tuple[int, int]:
    """(comparisons made, breaks) walking the running balance in printed order."""
    previous, compared, breaks = opening, 0, 0
    turned = False
    for transaction, following in zip_longest(transactions, transactions[1:]):
        if turned:  # already walked, with the row before it
            turned = False
            continue
        if transaction.balance_paise is None:
            previous = None
            continue
        if previous is not None:
            compared += 1
            if previous + _step(transaction, inverted) != transaction.balance_paise:
                turned = _turned(previous, transaction, following, inverted)
                compared += turned
                breaks += not turned
        previous = transaction.balance_paise
    return compared, breaks


def _turned(previous: int, first: Transaction, second: Transaction | None, inverted: bool) -> bool:
    """Whether two rows of one day follow from `previous` the other way round, as some banks print
    them. The balance then stands where the first printed of the two left it."""
    return (second is not None and second.date == first.date and second.balance_paise is not None
            and previous + _step(second, inverted) == second.balance_paise
            and second.balance_paise + _step(first, inverted) == first.balance_paise)


def balance_chain(transactions: list[Transaction], opening: int | None) -> Check:
    """Each row's balance follows from the one before; tries a savings and an inverted (loan) reading."""
    normal, inverted = (chain_breaks(transactions, opening, flag) for flag in (False, True))
    rows, breaks = min(normal, inverted, key=lambda result: result[1])
    if rows == 0:
        return Check("balance_chain", "skipped", {"rows": 0, "breaks": 0, "polarity": "normal"})
    polarity = "normal" if normal[1] <= inverted[1] else "inverted"
    return Check("balance_chain", "passed" if breaks == 0 else "failed",
                 {"rows": rows, "breaks": breaks, "polarity": polarity})


def _identity_holds(opening: int, closing: int, tally: Tally, charges: int, kind: str | None) -> bool:
    normal = abs(opening + tally.credits - tally.debits - closing) <= ROUNDING_TOLERANCE
    owed = opening - tally.credits + tally.purchases + charges  # a card: what is owed grows by purchases
    inverted = abs(owed - closing) <= ROUNDING_TOLERANCE
    if kind in ("credit_card", "loan"):
        return inverted
    return normal if kind == "savings" else normal or inverted


def _detail(compared: int, mismatched: int, scope: Scope | None) -> dict:
    """`scope` says the figures cover more than this Statement's rows (a bill listing several cards)."""
    return {"compared": compared, "mismatched": mismatched, **({"scope": scope.value} if scope else {})}


def summary_totals(tally: Tally, summary: Summary, kind: str | None, charges: int = 0,
                   scope: Scope | None = None) -> Check:
    """Sums equal the printed totals, and opening and closing follow from them. `charges` is the
    summary's charges figure; it is used only when no row (or set-aside plan interest) carries them."""
    results: list[bool] = []
    if summary.total_debit_paise is not None:
        # Some issuers print purchases alone, others include the tax rows in the debit total.
        results.append(summary.total_debit_paise in (tally.purchases, tally.debits))
    if summary.total_credit_paise is not None:
        results.append(summary.total_credit_paise in (tally.payments, tally.credits))
    if summary.opening_paise is not None and summary.closing_paise is not None:
        owed_charges = tally.charges if tally.charges is not None else charges
        # A card paid beyond what it owed is billed nothing, not less than nothing. Believed only
        # where both totals were printed and agree.
        ahead = (kind == "credit_card" and summary.closing_paise == 0 and results == [True, True]
                 and summary.opening_paise - tally.credits + tally.purchases + owed_charges < 0)
        results.append(ahead or _identity_holds(summary.opening_paise, summary.closing_paise, tally,
                                                owed_charges, kind))
    if not results:
        return Check("summary_totals", "skipped", _detail(0, 0, scope))
    bad = results.count(False)
    return Check("summary_totals", "passed" if bad == 0 else "failed", _detail(len(results), bad, scope))


def row_counts(transactions: list[Transaction], summary: Summary, scope: Scope | None = None) -> Check:
    """The numbers of debit and credit rows equal the printed counts."""
    printed = {"debit": summary.debit_count, "credit": summary.credit_count}
    results = [sum(t.direction == direction for t in transactions) == count
               for direction, count in printed.items() if count is not None]
    if not results:
        return Check("row_counts", "skipped", _detail(0, 0, scope))
    bad = results.count(False)
    return Check("row_counts", "passed" if bad == 0 else "failed", _detail(len(results), bad, scope))
