# Balances come from printed amounts, and a card bill is owed once

A balance is worked out from what statements print: a bank account's and a loan's from the balance after each transaction, a card's from the opening and closing of its bills. Nothing is stored (ADR 0016). Between two bills a card's is the last bill and the transactions since, and says that it was worked out; each new bill starts again from its printed amount.

A bill that lists several cards prints one amount for all of them. So what is owed belongs to the bill, not to the card: it is counted once, shown as one line that names its cards, and replaced by the next bill that shares any card with it.

Net balance is what the savings accounts held. Cards and loans are listed beside it and are not in it. Until 28 December 2026 it was less card bills; that changed because what a card owed on a given date is mostly not known. A balance is of a day. Until 1 January 2027 a day no statement covers showed the last known amount and its date; now that amount is carried on by the transactions known since, and marked as estimated.

## Considered options

- **An amount owed for each card**: rejected. Statements do not print it, and adding the printed ones counts a shared bill once for every card on it.
- **Adding up all transactions from the start**: rejected. One missing statement would make every later balance wrong, and bills round their amounts. Each printed amount sets the balance right; only an account with no statement at all is added up from 0.
- **Net balance less card bills**: what was first decided, then rejected by the user. Between bills a card's amount is only worked out, and often nothing is known of it. It now stands under Net balance as "After cards".
- **Loans in Net balance**: rejected by the user as overcomplicated. They are listed beside it.
- **Leaving out a day that is not covered**: rejected. Today would nearly always be empty.

## Consequences

- Every transaction has the balance after it: the printed one, else the day's close less what came later that day. A stretch whose transactions add up from one printed amount to the next is borne out; anything else is estimated and shown with "≈".
- One card's own balance cannot be shown where it shares a bill.
- A card that shared a bill and is missing from a newer one is taken to be within it, as a card not used in a month is not listed; only its own bill beside the others' shows that it left, and until that bill what it owes is unknown.
- Net balance falls or rises where a bank account's first statement begins, so those months are marked incomplete. A card never makes it incomplete.
- An account whose statements stopped more than 60 days before is listed apart, and a bank account so listed is left out of Net balance, as it no longer holds a month open either.
