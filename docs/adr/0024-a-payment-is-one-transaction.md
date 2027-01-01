# A payment is one transaction, whichever file tells of it first

PhonePe's export lists payments made from several of the user's accounts. Until 1 January 2027 it gave names only: a row that matched no statement waited and was not counted. Statements come weeks after the payments, so this month looked emptier than it was, and no balance could be told for a day after the last statement.

A row of the export is now a transaction like a statement's. Whichever file tells of a payment first makes the transaction, and the other adds what it knows: the bank its day, the balance and its text; PhonePe the full name and the time. The transaction keeps its id, and so its category and note. Files in either order give the same result.

They are paired one to one, in the same account, direction and amount, within a day: by the UPI reference, and where one side prints none, by the nearest day. Two references that differ are two payments. The export names an account only by a label, such as "HARBOUR R". Which account that is comes from the rows that pair by reference; a label that pairs with nothing asks the user.

With that, every transaction has the balance of its account after it, estimated until a statement bears it out (ADR 0021).

## Considered options

- **Temporary payments, dropped once a statement covers their day**: what was first thought of. Rejected by the user: a payment that PhonePe shows did happen. One that the covering statement lacks still counts, and its details say so.
- **Estimates only where PhonePe has seen most of an account's spending**: rejected by the user. Every account has one, marked "≈".
- **Asking once for the account of each label**: rejected. On real files each label led to one account by itself.

## Consequences

- A payment whose amount or day PhonePe and the bank print differently, by more than a day, counts twice. Its details show that only PhonePe tells of it.
- PhonePe's days do not count as covered: it sees only what was paid through it, so a month stays open until the statements come.
- Spent for the current month rises as soon as an export is added.
