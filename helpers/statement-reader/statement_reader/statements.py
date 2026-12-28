"""Regions -> contract Statements: grouping by account, rows, facts, normalising and Checks."""

from __future__ import annotations

import re
from dataclasses import replace
from datetime import date

from .checks.figures import balance_chain, row_counts, summary_totals
from .checks.tally import Tally
from .contract import Account, Period, Scope, Statement, Transaction
from .locate.regions import Region
from .log import emit
from .metadata.facts import Facts, read_facts
from .metadata.periods import fill_period
from .metadata.surface import Surface
from .normalize.roles import Role
from .normalize.rows import Built, build_transactions
from .segment.card_sections import CardSection, split_by_card
from .segment.rows import RawRow, segment_region
from .vocabulary import Vocabulary


def group_regions(regions: list[Region]) -> list[list[Region]]:
    """One group per account: a region whose heading names another account starts a new group."""
    groups: list[list[Region]] = []
    mask: str | None = None
    for region in regions:
        heading = region.heading
        if not groups or (heading and mask and heading.mask != mask):
            groups.append([])
            mask = None
        groups[-1].append(region)
        mask = mask or (heading.mask if heading else None)
    return groups


def segment_group(group: list[Region], vocab: Vocabulary) -> list[RawRow]:
    rows: list[RawRow] = []
    card: str | None = None
    for region in group:
        segmented = segment_region(region.lines, region.layout, vocab, card)
        card = segmented.card
        rows.extend(segmented.rows)
    return rows


def iso(value: date | None) -> str | None:
    return value.isoformat() if value else None


def _statement(section: CardSection, built: Built, everything: list[Transaction], tally: Tally,
               facts: Facts, period: tuple[date | None, date | None], scope: Scope | None) -> Statement:
    summary = replace(facts.summary)
    if summary.opening_paise is None:
        summary.opening_paise = built.opening_paise
    checks = [balance_chain(built.transactions, summary.opening_paise),
              summary_totals(tally, summary, facts.kind, facts.charges, scope),
              row_counts(everything, summary, scope)]
    return Statement(Account(facts.issuer, facts.kind, section.mask or facts.mask),
                     Period(iso(period[0]), iso(period[1])), summary, built.transactions, checks)


REVERSAL = re.compile(r"\s*reversal\b", re.IGNORECASE)


def _turn_reversals(built: list[Built], facts: Facts) -> None:
    """Some bills print a reversal as a debit and count it as money back. Where the printed totals
    do not agree, and agree exactly once every such row is money back, it is."""
    printed = (facts.summary.total_debit_paise, facts.summary.total_credit_paise)
    if facts.kind != "credit_card" or None in printed:
        return
    rows = [(b, i) for b in built for i, t in enumerate(b.transactions)
            if t.direction == "debit" and t.balance_paise is None and REVERSAL.match(t.description)]

    def agrees() -> bool:
        tally = sum((Tally.of(b.transactions, b.roles, b.plan_interest_paise) for b in built), Tally())
        return summary_totals(tally, facts.summary, facts.kind, facts.charges).outcome == "passed"

    if not rows or agrees():
        return
    before = [b.transactions[i] for b, i in rows]
    for b, i in rows:
        b.transactions[i] = replace(b.transactions[i], direction="credit")
    if not agrees():
        for (b, i), transaction in zip(rows, before, strict=True):
            b.transactions[i] = transaction


def make_statements(rows: list[RawRow], facts: Facts, surface: Surface, vocab: Vocabulary) -> list[Statement]:
    """One Statement per card section of `rows`, each normalised and Checked. A bill prints one
    summary for all its cards, so its totals and counts are Checked over every section's rows
    (Scope.BILL); the balance chain stays per section."""
    period = fill_period(facts.period, surface, vocab)
    sections = split_by_card(rows, facts.mask)
    scope = Scope.BILL if len(sections) > 1 else None
    built = [build_transactions(s.rows, vocab, facts.kind, period, facts.summary.opening_paise)
             for s in sections]
    _log_roles(built)
    _turn_reversals(built, facts)
    everything = [t for b in built for t in b.transactions]
    tally = sum((Tally.of(b.transactions, b.roles, b.plan_interest_paise) for b in built), Tally())
    return [_statement(s, b, everything, tally, facts, period, scope)
            for s, b in zip(sections, built, strict=True)]


def empty_statement(surface: Surface, vocab: Vocabulary) -> Statement | None:
    """The bill of a card on which nothing happened: it prints no table, and says so with totals of
    nothing, no charges, and the same balance at both ends. Anything less certain stays a file
    without a table."""
    facts = statement_facts(surface, None, vocab)
    period = fill_period(facts.period, surface, vocab)
    summary = facts.summary
    nothing = (summary.total_debit_paise == 0 and summary.total_credit_paise == 0 and facts.charges == 0
               and summary.opening_paise is not None and summary.opening_paise == summary.closing_paise)
    if not (nothing and facts.kind == "credit_card" and facts.issuer and facts.mask and all(period)):
        return None
    checks = [balance_chain([], summary.opening_paise),
              summary_totals(Tally(), summary, facts.kind, facts.charges),
              row_counts([], summary)]
    return Statement(Account(facts.issuer, facts.kind, facts.mask),
                     Period(iso(period[0]), iso(period[1])), summary, [], checks)


def _log_roles(built: list[Built]) -> None:
    """Counts only: how many rows played a part in an EMI plan."""
    roles = [role for b in built for role in b.roles]
    counts = {role.value: roles.count(role) for role in Role if role is not Role.ORDINARY}
    counts["plan_interest"] = sum(b.plan_interest_rows for b in built)
    if any(counts.values()):
        emit("row_roles", **counts)


def statement_facts(surface: Surface, group_heading, vocab: Vocabulary) -> Facts:
    return read_facts(surface, vocab, group_heading.mask if group_heading else None,
                      group_heading.kind if group_heading else None)
