# Transactions

Shows where the user's money goes and keeps every transaction, from statement files. It is not a budget and does not pay or move money. The approved design is `design/prototypes/transactions-3/`, and for categories and sorting payees `design/prototypes/categories/`; earlier ones are beside them.

## Places

| Place | Question | Covers |
|---|---|---|
| Analysis | Where does the money go, and what is changing? | This month so far, last month, 3, 6 or 12 whole months with this one so far, or any days |
| Transactions | What exactly was paid? | Everything, newest first, month after month. Dates, category, account or group, direction and search narrow it |
| Accounts | What did I have and owe, and how is each account used? | One day, and a page for each account and group over a period |

Each thing is in one place. What was Overview is in Analysis; what was Balances, and Accounts in Settings, is in Accounts.

## The list

- It starts with the newest payment. The bar on top says the month in view, with its totals of whatever is listed, and jumps to any month; from there it goes on both ways.
- A row says its account and what that account held right after it, with "≈" where that is estimated. A card's is below zero, and of its whole bill.
- A payment's details open beside the list only when it is pressed, and close again. On a phone they are a sheet.

## Accounts and groups

- Accounts of one bank and kind are a group from two on, by itself. A group or an account can be renamed; a group's name left empty is its own again.
- A group owes the sum of its bills, each once. A card on a shared bill has the bill's amount, said as that; what it alone spent shows by month, category and payee.
- An account's page has its balance over time, money in and out by month with the user's own transfers apart, where it goes, what repeats, a bank's lowest balance of each month or a card's bills and when they were paid, and its own list. Due dates are not known.

## Days of the user's own

Each end is a year, and where wanted a month and a day: From takes the first day of what is given, To the last. Chosen or typed ("may 2026", "12/6/26", "2027"). A day past the month's end is its last day. It applies at once.

## Balances

Worked out from what counted statements print (ADR 0021) and the transactions known since; nothing is stored.

- **After every transaction**: the printed balance, else the day's close less what came later that day. So a day's last row and its balance always agree.
- **Carried on** from the last printed amount, and over a gap between two statements. Before the first statement it goes back from what that opened with; with no statement at all it starts from 0. Each printed amount sets it right.
- **Estimated**, and shown with "≈", until a statement bears it out. Between two printed amounts that the transactions add up to, it is borne out.
- A payment only PhonePe tells of moves a balance only on a day no statement covers. On a covered day what the bank printed decides.

- **Net balance** is what the bank accounts held. Cards, loans, investments and cash are never in it. Cards are listed beside it with what they owed. Under it, **After cards** is Net balance less what the cards owed.
- A card bill is owed once, however many cards it lists. Between bills it is the last bill and the transactions since.
- A payment that waits for a card's statement is taken off each card only as far as that card shows receiving it. With nothing received, it is treated as any payment matched with no card.
- After a card's last bill, a payment from a bank account is taken off what is owed where it is matched to that card or names its number. One that only equals the bill counts only within 45 days of it, paid to nobody in particular (not a person or a shop), and where it fits one bill only and that bill fits one such payment only.
- A day statements do not cover shows the amount carried on, how far statements go, and names the bank accounts behind.
- A bank account or card whose last statement ended more than 60 days before the day shown, or before the newest statement if that is earlier, is listed apart.
- A day with no balance known for a bank account, as before its first statement, names it as not counted, and one with no amount known for a card, as where its bills print none, names it under the cards, unless it opened with nothing. Only a bank account makes Net balance incomplete.

A transaction says both its account's balance after it and Net balance, with After cards, at the end of its day. A day in the list closes with the chosen account's balance, or, with no account chosen, with Net balance. Neither is said where a search, a category, a payee or In and out narrows the list. Banks print no time, so there is no Net balance in the middle of a day.

Net balance and what Analysis says **stayed in the bank** can differ. The chief reason is cards: Spent counts a card purchase when it is made, and the money leaves the bank only when the bill is paid.

## Analysis

- **Left over** is money in less what was spent. Loans and investments are spending like any other (the user, 1 January 2027). A category switched off in Settings is listed apart and in no total.
- One month is compared with a usual one up to the same day: the running total against the average of up to six open months before, from three on. It goes as far as the bank account furthest behind.
- Longer periods are compared with the same shape moved back by whole months, so that the two never overlap, and only where statements cover both.
- The balance's course starts at the close of the day before the period, with every day up to 92, else every week and month end. It can be of Net balance, an account, cards on one bill or a group.
- Categories lists the top ones. Pressing one opens it in place: its subcategories, and under each the three paid the most. The line of a subcategory, or "All … payments", opens the list.
- Every month is always of the last twelve months, whatever the period. The line that opens sorting comes last.

## Decisions

| Question | Answer |
|---|---|
| Needs | `uv` on the Mac, to set up the statement reader (ADR 0015). The internet once, at set-up |
| Data in | PDF, XLS, XLSX and CSV statements the user adds, several at once, from any device; statements that arrived by mail, once allowed (ADR 0019). PhonePe's export, for payments and names |
| Holds | Every statement, unlocked, for good; what they print; the user's choices |
| Leaves the Mac | Nothing, unless "Guess categories with AI" is on: then names of businesses and of shipped categories, never of people (ADR 0026) |
| Secrets | Statement passwords, in one owner-only file in the module's folder. Never shown again, never in an answer, Activity or a log |
| By itself | Reads what was added, one file at a time. Looks for new statements in Mail at start, every six hours and on Check now, once allowed |
| Waiting items | A statement that needs a password, has a new account, or does not add up. Nothing else |
| Home | "Spent in January so far", against usual by the same day, and a bar of its categories |
| AI | Only to guess a shop's category, once turned on. A light purpose, with no tools |
| Undo | Every change, also after a restart |
| Removing its data | Deletes everything above, and the installed reader |

Later, not now: bank alert mails.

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
- **Loan accounts** count nowhere; what leaves a savings account for a loan is spent, under Loans.
- **Instalments** are card transactions like any other, spent in their month. A **plan** is a card's instalments of one count, numbered in order, about a month apart and of about one amount, each joined to the next nearest in amount. It is linked to the "transfer to merchant EMI" credit up to 45 days before its first, and so to the purchase that credit cancels, only where one plan and one credit fit: instalment times count must be near the purchase, 95% to 150% of it, as interest adds to it. A linked instalment takes the purchase's payee and category; a category chosen for it alone comes first. Any other is "Card EMI", under Other.
- **A purchase moved to instalments** is cancelled by the credit: the nearest of that amount on that card in the 90 days before, else the only larger one in the 7 days before, lowered by the credit. What was moved is not counted as paid to the shop, nor as received from it.
- **A refund** lowers its payee's category.
- **PhonePe** tells of payments as statements do (ADR 0024), and the same one counts once. Whichever file comes first makes it; the other adds its details: the day, balance and text from the bank, the full name and the time from PhonePe.
  - They pair one to one within a day, by UPI reference, and by amount and nearest day where one side prints none. References that differ are two payments.
  - Each label in the export, such as "HARBOUR R", leads to the account its rows pair with. One that pairs with nothing stops and asks which account it is.
  - A payment only PhonePe tells of counts. Its details say whether no statement covers its day yet, or one does and does not list it.
  - It covers no days: months stay open, and "statements go up to" ignores it.

## Payees and categories

A payee is worked out from every way a transaction was printed: the fullest name, joined with others when the UPI ID agrees, or when a cut-off name can be only one. Anything unclear stays apart. ICICI prints the payee before `UPI/` in its monthly statement and straight after the payer's remark in its date-range one; both are read.

Categories have two levels (ADR 0025). To start with:

| Category | Subcategories |
|---|---|
| Food | Groceries, Eating out, Delivery |
| Home | Rent, Domestic help, Electricity, Gas, Water |
| Bills | Mobile, Internet, Subscriptions |
| Transport | Fuel, Cabs, Tolls |
| Travel | Trains, Bus, Flights, Hotels |
| Shopping | |
| Health | Pharmacy, Doctor |
| Leisure | Sports, Gym, Movies, Events |
| Insurance | |
| Loans | |
| Investments | Mutual funds, Stocks |
| Family | the user's own |
| People | Friends |
| Other | Cash, Charges, Taxes |

Both levels are the user's to change. Only a category says whether it counts as spent. Removing one takes its subcategories, and all of it goes where the user says. Views add up by category and break it down by subcategory; asking for a category includes its subcategories.

The first that applies decides:

1. the user's choice for this transaction;
2. the user's choice for the payee;
3. how it was paid: cash, a bank's charge or interest, a tax, a lender;
4. a known shop or bank (a data file);
5. a telling word in a shop's name;
6. a clear word in the payer's note on that payment, such as "rent" or "gym", for money out only;
7. AI's guess, for a shop, where that is turned on;
8. a person goes to People, and is still unplaced; anything else is Not sorted.

**Sort payees** lists every person and shop nobody placed, and every guessed shop paid ₹1,000 or more in all, of all time, the most paid out first, each with the three categories the user uses most for people or for shops. Choosing any category for them places them, and is taken back in the same row. Analysis ends with the line that opens it. A payee with no name of its own or of the user's, only what kind of row it was ("UPI payment", "Card payment"), is neither listed nor counted there; its payments are categorised one by one.

**Guesses** (ADR 0026). "Guess categories with AI" is off at first. Turned on, and after statements are counted, shops nobody placed are asked about, only those beyond doubt a shop (a card or POS purchase that is not UPI, or a whole business word in a name printed whole on a UPI payment; no charge, instalment or transfer line, and nothing like the account holder's or a paid person's name; no digits or currency codes) and only with the shipped, unrenamed categories that count as spent, never Family, People or Friends, 40 names to a request and at most 20 requests a day, each name once. Only a confident answer applies, and the payee then counts as placed and says it is a guess. Choosing its category, also the guessed one, makes it the user's. An answer of medium confidence is a **suggestion**: never applied and in no total or list. It is only the first chip on that payee in Sort payees, "AI suggests Shopping", which places it like any other choice. It is ignored once the user chooses, or while its category is gone or not counted. Low confidence and "unsure" are dropped. Activity says how many were guessed, and Undo takes that lot back for good. Turned off, guesses stay. With no AI connection, or after a failure, the page says why; a failure is tried again an hour later.

**Small** payments are ₹200 or less, out, to a payee nobody placed. The list folds two or more on one day into one row.

## Months

- **Open** when every savings account is covered to the month's last day. An account whose statements ended more than 60 days before the newest one no longer holds a month up. Cards do not: an open month says which are behind.
  - Cards that share a bill are one here, as a card not used is not listed on it. A card that left its bill stands for itself.
  - It is behind while its newest bill and its cards' statements end before the month's last day, by at most 60 days.
  - It goes by the cards on its newest bill: "Harbour Card's statements go up to 17 November", "Statements of Harbour Card and Travel Card go up to 17 November", or "Statements of 3 cards on one bill go up to 17 November".
  - With several behind, the one furthest behind is named and the rest counted: "Harbour Card's statements go up to 17 November, 2 more behind". Where two end on that day and each is a single card, both are named.
- **Usual** is the average of up to six open months before it, from three on. Months that are not open are never compared.
- The chart has twelve months and steps back a year at a time.
- **Monthly**: a payee paid in at least three months running, about once a month, on a similar day. Instalments end, so they are left out.

## Privacy

Account numbers show their last digits only, and a PAN in printed text is masked, in every answer, also to search. Activity names a file's bank and period, a payee only where the user acted on one, and never an amount, a note or printed text. Logs and error details hold counts and codes.

## Limits

20 MB a file, 200 files waiting. A file is untrusted: the reader has no network use, runs with a time limit and little environment, and what it answers is checked before it is kept.

## States

Not set up, setting up, set-up failed (with the reason and Try again); empty; reading, with how many files are left; a stop; partly in; Mac away on a phone (what was seen stays readable).
