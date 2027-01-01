# Transactions

Shows where the user's money goes and keeps every transaction, from statement files. It is not a budget and does not pay or move money. A balance is of a day, never of now. The approved designs are `design/prototypes/transactions/` and `design/prototypes/balances/`.

## Places

| Place | Question | Covers |
|---|---|---|
| Overview | How did this month go? | One month, with its Net balance |
| Transactions | What exactly was paid? | Any dates: a month, or From and To. A search looks through everything |
| Balances | What did I have and owe on this day? | One day, no charts |
| Analysis | What is changing over time? | 3 months or more. Every month is its last part |

## Balances

Worked out from what counted statements print (ADR 0021); nothing is stored.

- **Net balance** is what the bank accounts held. Cards, loans, investments and cash are never in it. Cards are listed beside it with what they owed.
- A card bill is owed once, however many cards it lists. Between bills it is the last bill and the transactions since, said to be worked out.
- A payment that waits for a card's statement is taken off each card only as far as that card shows receiving it. With nothing received, it is treated as any payment matched with no card.
- After a card's last bill, a payment from a bank account is taken off what is owed where it is matched to that card or names its number. One that only equals the bill counts only within 45 days of it, paid to nobody in particular (not a person or a shop), and where it fits one bill only and that bill fits one such payment only.
- A day statements do not cover shows the last known amount with its date, and names the bank accounts behind.
- A bank account or card whose last statement ended more than 60 days before the day shown, or before the newest statement if that is earlier, is listed apart.
- A day with no balance known for a bank account, as before its first statement, names it as not counted, and one with no amount known for a card, as where its bills print none, names it under the cards, unless it opened with nothing. Only a bank account makes Net balance incomplete.

A transaction says both its account's balance after it, where one was printed, and Net balance at the end of its day. A day in the list closes with the chosen account's balance, or, with no account chosen, with Net balance. Neither is said where a search, a category, a payee or In and out narrows the list. Banks print no time, so there is no Net balance in the middle of a day.

Net balance and what Analysis says **stayed in the bank** can differ. The chief reason is cards: Spent counts a card purchase when it is made, and the money leaves the bank only when the bill is paid.

A month's list adds up to everything that went out, which is more than Spent where the month had loans, investments or another category that does not count. The list of one whole month, with nothing else filtered or searched, says both: "₹1,10,466 spent, ₹89,150 loans and investments". The figures are Overview's for that month, and are said only where they come to the list's sum.

## Analysis

Over 3, 6 or 12 months, a financial year from April to March, or days of the user's own, up to ten years, which may be shorter than three months.

- **Left over** is money in less what was spent and paid towards loans. What went into Investments was set aside; the rest stayed in the bank.
- It is compared with the same length of time just before, a financial year with the same months a year earlier, and only where statements cover both in full.
- The balance's course starts at the close of the day before the period, with every day up to 92, else every week and month end.
- Every account is shown, whichever one the chart draws: each choice (cards on one bill are one) on the same days as Net balance. An amount older than the last day says of which day it is, and an account with nothing known in the period, or silent since long before it, is left out. Cards that share a bill go by the names on the newest.
- The bank rows add up to Net balance. An account whose statements stopped more than 60 days before is listed apart, as on Balances, with its last amount and date.
- Every month is its last part, always of the last twelve months.

## Decisions

| Question | Answer |
|---|---|
| Needs | `uv` on the Mac, to set up the statement reader (ADR 0015). The internet once, at set-up |
| Data in | PDF, XLS, XLSX and CSV statements the user adds, several at once, from any device; statements that arrived by mail, once allowed (ADR 0019). PhonePe's export, for names only |
| Holds | Every statement, unlocked, for good; what they print; the user's choices |
| Leaves the Mac | Nothing |
| Secrets | Statement passwords, in one owner-only file in the module's folder. Never shown again, never in an answer, Activity or a log |
| By itself | Reads what was added, one file at a time. Looks for new statements in Mail at start, every six hours and on Check now, once allowed |
| Waiting items | A statement that needs a password, has a new account, or does not add up. Nothing else |
| Home | "Spent in November": the latest open month, against usual, and a bar of its categories |
| AI | None |
| Undo | Every change, also after a restart |
| Removing its data | Deletes everything above, and the installed reader |

Later, not now: bank alert mails; AI suggestions for shops.

## A statement

1. **Added.** Kept in the module's folder under its own id. The very same file again is refused, saying when it was added.
2. **Read** by the reader, in a process of its own, at most 60 seconds, saved passwords tried first.
3. **Counted**, when at least one of its checks passed, none failed, and its accounts are known. Activity says so with the bank and the period, and Undo takes the statement out again.
4. Or it **stops**, and waits for the user:

| Stop | When | The user |
|---|---|---|
| `password` | No saved password opens it | Types it, and may keep it for later files |
| `account` | It is about an account not here yet | Accepts it, names it, or says which one it is |
| `figures` | A check failed, or nothing could be checked | Counts it anyway or leaves it out |

One stop at a time: an unlocked file can still stop for its account. The first statement ever stops for its accounts too. A file that is no statement is a failure, listed until dismissed. One file that stops or fails never holds up the next.

## Statements from Mail

"Get statements from Mail" is off at first. Turned on, Transactions asks Mail for senders that look like they send statements and lists them; nothing is fetched yet. One whose mails never have a file is only named, as there is nothing to fetch. The user turns a sender on and says how far back: only new ones, 3, 6 or 12 months, or everything there is. Then:

- Files of that sender's statement mails are fetched, oldest first, a few at a time, and go the same way as files added by hand: read, counted, or stopped for a password, an account or figures.
- A **check** looks at the senders that are on for new statements. It comes when a sender is turned on, at each start, every six hours, on "Check now", and as soon as Mail says that a statement came: a few minutes after it is in the mailbox. "Last checked" and the six hours count from checks only.
- A **sender search** looks for addresses that send statements, and fetches nothing. A short one follows a check at a start, after six hours, on "Check now" and on Mail's word, as a bank may write from a new address: only in the mail since the last search, less a day. It adds addresses not known that have sent a file and changes no other. They are listed first, marked New, and nothing is fetched from them until turned on. "Find new senders" searches all of the mail.
- Checks and searches are asked of Mail apart from each other, so a check runs at once while a search goes on, and a failure of one does not pause the other. The short search waits until no check is left; all of the mail is searched without waiting, and makes a short one that waits needless. One search goes on at a time. What asks for a short one while any search runs has it made after that, as Mail may have looked before the mail came. Turned on, it searches first and then checks.
- Asking again meanwhile starts nothing over: a sender still to be looked at keeps its place, and one already done, or being looked at, has its mails listed once more, so that a statement that has just come is not missed. A pause after a failure is cut short only by what the user asks.
- A search of all the mail that ran out of time removes no sender that is still to be decided about.
- The page says what goes on, and both at once: which sender of how many is being checked and for how long; that senders are being searched for, all the mail or the latest, and for how long. For the last finished check it says how long it took, without the time it stood still, and how many new statements it brought (one in which every look failed is not told); for the last search of all the mail, when it ended, how many senders with a file were not known before and whether it ran out of time; and for each sender the day of the newest statement mail the last search saw or that was fetched.
- How long each step takes is written to `mail-steps.log` in the module's folder (a second file holds the older lines past 128 KB), as durations and counts only: never an address, a subject or a file's name.
- A file already here, by its content, is passed over in silence. A mail is looked at once; one whose file could not be fetched after three tries is left for the next look, and holds up neither its sender's other mails nor other senders. One that Mail says can never be offered is not asked for again.
- A shorter time, also by undo, drops the older mails not yet fetched. Turned off and on again, Transactions looks for senders and then fetches from those already on.
- Turning a sender off, or the link, stops fetching. What was counted stays.
- A longer time chosen later fetches the older ones too.
- When Mail cannot give (signed out, off, no internet) the page says why, and it goes on by itself later. No waiting item: the user can always add a file.
- Activity: "Statements from Mail" with the sender's name and how many, once for each look that brought something; each statement then has its own entry as always. Mail records each file it hands over.

## What counts

- **Once.** The same transaction in two statements counts once and keeps every way it was printed; the fullest shows. It may stand a day apart, or up to four over bank holidays where its reference agrees, or its balance and a transaction id in its text. Two real payments that look alike on one statement are two.
- **Out and in** are what leaves and reaches the user's savings accounts and cards.
- **Transfers** count nowhere: between own accounts, and card bills. Found by reference, account number, bill wording, or an amount that fits only one pair within a day. What fits several is left alone.
- **Card bills** never count while a card is **awaited**: its statements end before the payment's day, by at most 45 days. A card long silent, its statements ended more than 60 days before the newest of any account, is not. The payment then takes the receipts within a day that fit in it and in no other open payment, and says how much is **waiting**. Several payments of one amount take receipts of exactly that amount in order, where there is one for each. With no card awaited, a payment the receipts here do not cover, as the bill of a card with no statements, counts as spent, under Other, until a statement arrives. A card payment is one row: "Card bills, 3 cards".
- **Not a transfer**, said by the user, is remembered. The side that paid counts as out; the receiving side of a card bill still counts nowhere.
- **Loan accounts** count nowhere; what leaves a savings account for a loan counts under Loans.
- **Instalments** are card transactions like any other, spent in their month. A **plan** is a card's instalments of one count, numbered in order, about a month apart and of about one amount, each joined to the next nearest in amount. It is linked to the "transfer to merchant EMI" credit up to 45 days before its first, and so to the purchase that credit cancels, only where one plan and one credit fit: instalment times count must be near the purchase, 95% to 150% of it, as interest adds to it. A linked instalment takes the purchase's payee and category; a category chosen for it alone comes first. Any other is "Card EMI", under Other.
- **A purchase moved to instalments** is cancelled by the credit: the nearest of that amount on that card in the 90 days before, else the only larger one in the 7 days before, lowered by the credit. What was moved is not counted as paid to the shop, nor as received from it.
- **A refund** lowers its payee's category.
- **PhonePe** gives names: a row is matched by its UPI reference and amount within a day, whichever of the two files comes first. A row that matches nothing waits and is not counted.

## Payees and categories

A payee is worked out from every way a transaction was printed: the fullest name, joined with others when the UPI ID agrees, or when a cut-off name can be only one. Anything unclear stays apart. ICICI prints the payee before `UPI/` in its monthly statement and straight after the payer's remark in its date-range one; both are read. Ten categories to start with: Family, Home and bills, Groceries, Eating out, Travel and transport, Shopping, Friends and others, Loans, Investments, Other.

The first that applies decides: the user's choice for this transaction; the user's choice for the payee; a known shop, bank or lender (a data file); a person goes to Friends and others; anything else is Not sorted.

**Who is this?** lists people and shops nobody placed: largest first, at most ten, ₹1,000 or more paid out over the last six open months. Choosing any category for them, Friends and others included, places them.

**Small** payments are ₹200 or less, out, to a payee nobody placed. The list folds two or more on one day into one row.

## Months

- **Open** when every savings account is covered to the month's last day. An account whose statements ended more than 60 days before the newest one no longer holds a month up. Cards do not: an open month says which are behind.
  - Cards that share a bill are one here, as a card not used is not listed on it. A card that left its bill stands for itself.
  - It is behind while its newest bill and its cards' statements end before the month's last day, by at most 60 days.
  - It goes by the cards on its newest bill: "Harbour Card up to 17 November", "Harbour Card and Travel Card up to 17 November", or "3 cards on one bill up to 17 November".
  - With several behind, the one furthest behind is named and the rest counted: "Harbour Card up to 17 November, 2 more behind". Where two end on that day and each is a single card, both are named.
- **Usual** is the average of up to six open months before it, from three on. Months that are not open are never compared.
- The chart has twelve months and steps back a year at a time.
- **Monthly**: a payee paid in at least three months running, about once a month, on a similar day. Instalments end, so they are left out.

## Privacy

Account numbers show their last digits only, and a PAN in printed text is masked, in every answer, also to search. Activity names a file's bank and period, a payee only where the user acted on one, and never an amount, a note or printed text. Logs and error details hold counts and codes.

## Limits

20 MB a file, 200 files waiting. A file is untrusted: the reader has no network use, runs with a time limit and little environment, and what it answers is checked before it is kept.

## States

Not set up, setting up, set-up failed (with the reason and Try again); empty; reading, with how many files are left; a stop; partly in; Mac away on a phone (what was seen stays readable).
