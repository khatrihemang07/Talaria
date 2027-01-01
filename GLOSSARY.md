# Talaria

A personal app made of nearly independent modules that run on one main device and can be viewed from others.

## Language

**Module**:
A self-contained area of Talaria, such as Mail or Transactions, that the user turns on or off. Off until turned on.
_Avoid_: Plugin, extension, add-on

**Engine**:
The one device that meets the prerequisites, holds the data and does the modules' work.
_Avoid_: Server, host, main device

**Companion**:
A device running Talaria that relies on the engine for data and work.
_Avoid_: Client, remote

**Pairing**:
The one-time step that makes a device a companion of an engine, by scanning or typing a code the engine's side shows.
_Avoid_: Sync, linking, login

**Paired device**:
A companion the engine recognises, with the same powers as sitting at the engine, until it is removed.
_Avoid_: Trusted device, session, peer

**Saved copy**:
What a companion last saw, kept so it can be read when the engine does not answer, and shown while an answer is on its way where nothing is known to have changed since. It is never changed on the companion.
_Avoid_: Cache, replica, offline data, sync

**Prerequisite**:
Something a device must have before it can be the engine, or before a particular module can be turned on.
_Avoid_: Dependency, requirement

**AI connection**:
A configured way for Talaria to reach AI, shared by all modules: either an endpoint or a local command-line tool.
_Avoid_: Provider, integration

**Default connection**:
The AI connection a module uses unless the user chose another, or none, for it.
_Avoid_: Primary, main connection

**AI request**:
One question put to an AI connection, by a module or to test the connection.
_Avoid_: Call, completion, generation

**Purpose**:
What a module uses AI for, such as writing replies. Every AI request names one.
_Avoid_: Feature, use case, task

**AI record**:
The lasting details of every AI request: what it was for, how it went and what it cost, never its text.
_Avoid_: Usage log, history, telemetry

**AI cost**:
What a request's tokens come to at the service's prices, reported by it or worked out by Talaria, whether or not a plan covers it.
_Avoid_: Estimate (which means a number about the user's work), bill, spend

**Conversation**:
Mails that answer one another, as Gmail groups them. Lists, reading, archiving and replying work on conversations, not on single mails.
_Avoid_: Thread (in what the user reads), chain

**Mailbox**:
The one Google account whose mail Talaria holds, and how that copy stands: connected, loading, up to date, behind or signed out.
_Avoid_: Account (which means an AI sign-in), inbox

**Folder**:
Where a conversation lives in Mail, by what it says and never by who sent it. A folder can hold **sections**, such as Statements in Banking. A conversation is in exactly one place. The folders are the user's to rename, move, merge and add.
_Avoid_: Label (Gmail's own mark), category, kind, tag

**Record**:
What Mail keeps beside a conversation and Gmail does not have: its place, headline, summary, facts, what it wants, and what the user said about it. It outlives the mail itself.
_Avoid_: Note, metadata, cache

**Need**:
What a conversation wants from the user now, such as a bill to pay or an answer, until it is done, dropped or its time has passed. Shown under To do. Mail's needs are not waiting items.
_Avoid_: Task, reminder, action, needs you (a stage of an application)

**Unsure**:
A conversation nothing could place. It stays in the inbox until the user places it.
_Avoid_: Other, uncategorised

**Account**:
The sign-in an AI connection uses when it is not the tool's own. Two connections to the same tool can use different accounts.
_Avoid_: Profile, identity

**Home**:
The screen Talaria opens to, drawing together what enabled modules have to show.
_Avoid_: Dashboard

**Waiting item**:
Something in an enabled module that cannot move on until the user acts, such as an application to approve.
_Avoid_: Notification, alert, task, to-do

**Figures**:
The few numbers an enabled module offers to Home, such as unread mail or money spent this month.
_Avoid_: Stats, metrics, widget

**Activity**:
The one lasting record of everything that changed in Talaria: what modules did, on their own or at the user's request, and changes to settings, modules and paired devices. Each entry says when, where and from which device, and can be undone where that is possible.
_Avoid_: History, log, recent

**Application**:
One job the user asked Auto Apply to apply for, from its link to the company's confirmation.
_Avoid_: Run, submission

**Ready**:
An application that was added, or stopped by the user, and waits to be started.
_Avoid_: Draft, saved, pending

**Stage**:
Where an application stands among the five the list shows: Ready, Queued, Needs you, Applied or Over.
_Avoid_: Status, tab, column

**Attempt**:
One go at an application, by one AI session.
_Avoid_: Retry, run, session

**Stopped**:
An application that ended its turn without being sent. It says why, and either waits for the user or is over. One the user stops is Ready again instead, unless it may have been sent.
_Avoid_: Blocked, failed, stuck

**Message**:
What the user writes to an application, or Talaria writes back there. It is kept on the application and acted on by code from what it means.
_Avoid_: Chat, comment, note, reply

**Asks you**:
An applied application whose company asked by mail for something, such as a test by a day. It waits under Needs you until the user says it is done.
_Avoid_: Action required, pending, task

**Suggestion**:
A mail that is probably about an application, with why. Nothing changes until the user says it is.
_Avoid_: Match, guess, possible reply

**Profile**:
The facts about the user that forms are answered from, each kept once.
_Avoid_: Answer bank, memory, knowledge

**Limits**:
What rules a posting out for the user: years of experience, places and graduation year.
_Avoid_: Filters, preferences

**Implied answer**:
An answer the profile does not state, given because the resume supports it or because it is a sensible default. It is listed with its reason.
_Avoid_: Guess, assumption

**Entry**:
One job, project, degree, position or achievement of the user's, which holds its highlights.
_Avoid_: Section, item

**Highlight**:
One small story of the user's work: what it was before, what they did, with what, and the result. What a resume's lines are written from.
_Avoid_: Bullet, fact, master resume

**Telling**:
What the user says about their work in their own words, and what Talaria made of it.
_Avoid_: Chat, prompt

**Estimate**:
A number worked out from things the user knows, used only once they accept it. Its working is kept.
_Avoid_: Guess, approximation

**Stretched skill**:
A skill the user has not used, listed because it is close to one they have. It never appears as something they did.
_Avoid_: Fake skill, to-learn

**Kind of role**:
A sort of job the user looks for, such as Software Engineer, that a general resume is made for.
_Avoid_: Lane, track

**General resume**:
A one-page resume for a kind of role.
_Avoid_: Role resume, base resume, master resume

**Tailored resume**:
A one-page resume for one posting.
_Avoid_: Custom resume

**Pitch**:
What a resume argues, decided before it is written: the reasons to call, and the points under each entry, in the order they convince.
_Avoid_: Outline on its own, strategy, plan

**Reviewer**:
The readings of a written resume by AI: one as someone hiring who has never heard of the person and sees only the job and the page, one checking that the highlights bear out every line.
_Avoid_: Judge, critic, grader

**Gap**:
Something postings want that no highlight shows. Worth adding lists the most wanted ones.
_Avoid_: Weakness, missing keyword

**Statement**:
A file from a bank, card company or lender that lists transactions over a period. It counts at once when its figures add up and its accounts are known.
_Avoid_: Import, export, feed

**Sender**:
An address Mail found that sends statements, which the user turns on or off. Only a sender that is on has its statements fetched.
_Avoid_: Source, bank (a bank can have several addresses)

**Check**:
Looking at the senders that are on for new statements. Talaria does it by itself, and when asked.
_Avoid_: Sync, refresh, search (which means a sender search)

**Sender search**:
Looking through mail for addresses that send statements, all of it or only the latest. It fetches nothing.
_Avoid_: Check, scan

**Bank account**:
A savings account, card or loan of the user's that statements are about. The screens say account where nothing else could be meant.
_Avoid_: Account on its own in documents (which means an AI sign-in), wallet

**Account group**:
The bank accounts of one bank and one kind, such as all its credit cards, where there are two or more. It forms by itself and can be renamed. One group may have several card bills.
_Avoid_: Folder, portfolio, family

**Transaction**:
One movement of money on one bank account, counted once however many files tell of it: statements, PhonePe's export, or both.
_Avoid_: Entry, record, expense

**Payee**:
The person, shop or company on the other side of a transaction, whichever way the money went. Known by the name read from statements, or the one the user gave.
_Avoid_: Counterparty, merchant, party

**Category**:
What payments to a payee are for, such as Food. It belongs to a payee; one transaction can be given its own.
_Avoid_: Tag, label, bucket, group

**Subcategory**:
A narrower part of one category, such as Groceries in Food. There are no parts of a part, and a payee need not have one.
_Avoid_: Child, tag, type

**Placed**:
A payee whose category the user said, or that is known or guessed without asking. A person is unplaced until the user says.
_Avoid_: Classified, mapped, tagged

**Guess**:
A shop's category as AI said it, from the shop's name, where nothing else said one. It is said to be a guess until the user places the payee.
_Avoid_: Suggestion (which is about an application), prediction, auto-category

**Not sorted**:
Where a shop's payments are until someone says what they are for. They count as spent.
_Avoid_: Uncategorised, unknown

**Place**:
To say what category a payee's payments belong to, once, for all of them.
_Avoid_: Classify, tag, assign

**Spent**:
The payments of a period in the categories that count as spent, less money back. Every category counts, loans and investments too, unless the user says it does not. Transfers never do.
_Avoid_: Expenses, outgoings

**Transfer**:
Money between the user's own bank accounts, or paid towards their own card's bill. Counted nowhere. A card payment counts nowhere also while a card's statement is awaited.
_Avoid_: Internal transfer, self transfer

**Open month**:
A month whose statements are in for every bank account to its last day, cards aside. Only open months are compared.
_Avoid_: Complete, closed or finalised month

**Usual**:
The average of up to six open months before the one shown, from three on. A month still running is compared with what is usual by the same day.
_Avoid_: Baseline, budget, normal

**Balance**:
What a bank account held, or on a card or loan what was owed, after a transaction or at the end of a day. Cards that share a bill have one together. **Estimated**, and marked "≈", where no statement bears it out yet.
_Avoid_: Current balance, live balance, funds

**Net balance**:
What the savings accounts held at the end of a day, estimates included. Cards, loans, investments and cash are outside it.
_Avoid_: Net worth, total balance, wealth

**After cards**:
Net balance less what was owed on cards that day.
_Avoid_: Real balance, available balance

**Instalment**:
One month's part of a card purchase paid over several months, interest included. It counts as spent in its month.
_Avoid_: EMI, loan

**Card bill**:
One amount owed to a card company at the end of a period, whichever and however many cards it lists.
_Avoid_: Invoice, card statement (which is the file)

**Period**:
The days Analysis or an account's page looks at: this month or the last, some whole months with this month so far, or days of the user's own.
_Avoid_: Range, window, timeframe

**Left over**:
Money in of a period less what was spent.
_Avoid_: Savings, surplus, profit

**Offer**:
Something one module hands another when asked, only once the user has allowed that link.
_Avoid_: Event, integration, permission

**Sandbox**:
The separate copy of Talaria filled with invented data, for trying the design and new modules without touching real data.
_Avoid_: Demo, test mode, mock
