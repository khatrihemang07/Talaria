# Sandbox modules

What the Sandbox shows: Mail, Auto Apply, Transactions and Resume, which are the real modules (`crates/modules/*`) on an invented mailbox, invented work and invented statements. "Now" is 26 December 2026, 10:20. The data starts afresh when the app restarts or the module's data is removed, survives turning a module off and on, and nothing is sent anywhere. What a module held is made again when the app starts, so nothing undone or done before then is there to undo.

Activity (`activity.db`) starts afresh with the sample data, each time the Sandbox engine is built, with three past entries: Applied (16 Dec), Statement counted (19 Dec) and Applied (23 Dec). The engine records every action; a module's `Change` says how it reads (`title`, `detail`, `item`), never holding a message body, a setting's value or a secret. Each module's `Manifest.contract` comes from `src/contracts.rs`, written by `make bindings`.

Read with `module_query`, change with `module_act`. Both take `{ module, name, input }`. Every action returns an `Outcome` with an undo token for `undo`. Input and result types are generated into `ui/src/modules/<id>/types.ts` as `<Name>Queries` and `<Name>Acts`.

Every module is turned on at first launch.

## mail

What Mail does is in `docs/modules/mail.md`; its queries and actions are those of the real module. No prerequisite. In the Sandbox:

- The account is `sam@example.com` (Sam Carter), connected at first launch, with about 83 conversations.
- Sorting is on. The mailbox is shaped like the approved prototype's: about 40 mails today and 150 within 30 days, orders, applications, bills, payments, trips, codes (one still good), junk, offers, newsletters and a long conversation, with senders' icons drawn for it and no network. Invented records stand in for what AI, codes and rules would have read, and made-up answers for its questions. Folders, records and their actions are in `docs/modules/mail-folders.md`.
- Sending waits the real 10 seconds and then works, except to `fail@example.com`, which is refused.
- `disconnect` and `connect` work without Google: `connect` takes any text but a Web application client, opens no browser and succeeds after about 2 seconds.
- Web images are built-in pictures; nothing is fetched. Saved attachments go into `Documents/Talaria` inside the Sandbox's own data folder, not the user's Documents.
- Replies by AI go to the Sandbox's sample AI once a connection is set up.
- What it hands to Transactions is mail of its own, not shown in Mail: six monthly statements from `estatement@harbourbank.example`, three from `statements@harbourcard.example` whose files need the password, a bill with only a link, a mail that says statement and is none, and a look-alike of the bank that fails the check.

Settings: `frequency`, `about`, `tone`.

## apply

What Auto Apply does is in `docs/modules/apply.md`; its queries and actions are those of the real module. No prerequisite. In the Sandbox:

- Sam Rivers, with a profile, two added resumes and sign-ins, and 60 jobs in every state over three weeks: several at one company, a few tried twice, two ready and unread, one the user stopped. The one up for review goes with a resume tailored for it.
- A queued job runs at launch and plays itself out over about 45 seconds: the agent's sentences, each thing it does, a drawn picture that changes with it, a cost that grows and what is waited for, once long enough to be said.
- Read jobs hold an invented posting in sections, with facts, things to watch for and fit. A few have a company's version that differs from the job board's; some a bond, shifts or travel; some a requirement that is not met; a few say very little.
- Nothing is opened or sent: an invented browser fills an invented form. A link with `question`, `captcha`, `code`, `closed`, `noway` or `senior` in it stops accordingly (one of the sample jobs had no way to apply), and one with `slow` in it is played out like the one at launch.
- Any job can be written to. An invented reader understands a few phrasings (where to click, a notice period, review first, the general resume, apply again, mark it sent, a question). One job holds an answered question and one waits for a yes to a second application. The slow job hears a message and answers it.
- With "Use resumes from Resume" on, new jobs get theirs from the Sandbox's Resume. A general one is there already; tailoring needs a connection, as above.

- A few applied jobs have heard back by invented mail: received, a test by a day, an interview, an offer, a rejection, and one mail that is only probably about one of several jobs at a company. They stand there with "Follow replies in Mail" off, as after it was turned off.

Settings: `mail_codes`, `resumes`, `replies`.

## money (Transactions)

What Transactions does is in `docs/modules/money.md`; its queries and actions are those of the real module. No prerequisite, and no `uv`: the reader is invented. In the Sandbox:

- Northway Bank, Harbour Bank, Harbour Card and Northway Loan, about 95 transactions a month. January to November 2026 are open; December is partly in, from the card statement up to the 18th.
- One stop of each kind waits: a Harbour Bank statement behind a password (it is `sandbox`), a new card ending 4417, and a Northway Bank statement that does not add up.
- One password is saved, "Northway statements".
- A file added is never opened. Its name decides what comes of it:

| Name holds | What happens |
|---|---|
| `harbour-bank-2026-MM.pdf` | Harbour Bank's statement of that month, the same payments as the one already there |
| `harbour-card-locked-2026-MM.pdf` | Harbour Card's statement of that month, behind the password `sandbox` |
| `locked` otherwise | Asks for a password; `sandbox` opens it |
| `new-account` | Stops for the new card ending 4417 |
| `does-not-add-up` | Stops for its figures |
| `name-at-the-end` | A Harbour Bank statement that prints the payee last, which counts |
| `card-bills` | A payment on 19 December over the two Harbour cards, part received, the rest waiting for a card statement |
| `unreadable` | Fails: no list of transactions |
| `crash` | Fails: the reader could not read it |
| `slow` | Is read for about 8 seconds, then counts |
| anything else | A short Harbour Card statement, 19 to 24 December, that counts |

The very same content under the same or another name is refused.

Settings: `mail_statements`. Turned on, the senders of Mail's invented statement mails are found (see `mail` above, whose files have the names in this table): six months from Harbour Bank count at once, and the card's three wait for the password.

## resume

What Resume does is in `docs/modules/resume.md`; its queries and actions are those of the real module. No prerequisite. In the Sandbox:

- The person is Sam Carter: six entries with their highlights (an open question, an estimate to accept, one new, one suggested), three tellings, both general resumes, tailored ones for Maplewood and Pinecrest, and three gaps under Worth adding.
- What asks AI needs a connection, as in the real app: add any tool in Settings, AI. The sample AI answers in the shapes asked for, from what was asked: a telling becomes a highlight in the words told, a posting is read for a few technologies, a page is written from the highlights, and a change shortens a line or takes one out.
- A repository's folder is not looked at: any path is accepted and one suggestion comes back.
- Pages and their PDFs are drawn as in the real module.

It has no settings.

## For hosts

`talaria_sandbox::engine(data_dir, platform, version, device_name)` builds the whole Sandbox engine and starts its modules. The apps, on the Mac and on Android, call `open` and later `start` in its place, so that the window need not wait for the modules. Call `Engine::on_change` to be told when to refresh and `Engine::shutdown` at quit. Pass `Caller::here(&engine)` to `api::dispatch` for the host's own window.

## Dev server

`make serve` answers `POST /call` with `{ "method": …, "params": … }` and serves `ui/dist-sandbox`, on 127.0.0.1:47832. Success is status 200 with the result as JSON; failure is a 4xx or 5xx status with an `AppError` as JSON. Every call counts as this Mac's own.

A real `Link` stands in front of its engine, so the device methods work. It never runs Tailscale (access from browsers reports `not_installed`), and the pairing code shows the invented address 192.0.2.1, so a phone cannot find the dev server from it: pair phones with the Sandbox app. While a phone code shows, the link listens for phones on port 47421, or a free one if that is taken. `--reset` forgets paired devices too.
