# Sandbox modules

The four sample modules in `crates/talaria-sandbox`, filled with invented data. "Now" is 26 December 2026, 10:20. Their data is held in memory: it survives turning a module off and on, starts afresh when the app restarts or the module's data is removed, and nothing is sent anywhere. Undo tokens do not survive a module starting again (`undo_survives_restart` is false).

Activity (`activity.db`) starts afresh with the sample data, each time the Sandbox engine is built, with three past entries: Interview (18 Dec), Applied (23 Dec) and Corner Market (24 Dec). The engine records every action; a module's `Change` says how it reads (`title`, `detail`, `item`), never holding a message body, a setting's value or a secret. Each module's `Manifest.contract` comes from `src/contracts.rs`, written by `make bindings`.

Read with `module_query`, change with `module_act`. Both take `{ module, name, input }`. Every action returns an `Outcome` with an undo token for `undo`. Input and result types are generated into `ui/src/modules/<id>/types.ts` as `<Name>Queries` and `<Name>Acts`.

Mail, Auto Apply and Transactions are turned on at first launch. Resume starts off.

## mail

Needs a mail account.

| Query | Input | Result |
|---|---|---|
| `list` | `{ filter?: "all" \| "unread" }` or `null` | `MailList`: unread count, account, rows |
| `read` | `{ id }` | `MailDetail`: body and, when suggested replies are on, a draft in each tone plus the preferred `tone`. Does not mark as read |

| Action | Input | Notes |
|---|---|---|
| `reply` | `{ id, text }` | A text naming 14:00 or 16:30 (not both) puts the interview under coming up at that time |
| `archive` | `{ id }` | |
| `no_reply_needed` | `{ id }` | Only for a mail that is waiting |
| `send` | `{ to, subject, body }` | A new mail |

Settings: `account`, `frequency`, `drafting`, `tone`, `notify`, `signature`.

## apply

No prerequisite.

| Query | Input | Result |
|---|---|---|
| `list` | `{ status?: Status }` or `null` | `ApplyList`: counts and applications |
| `detail` | `{ id }` | `ApplicationDetail`: `match`, `gap` and `note` are filled for the prepared one only |

| Action | Input | Notes |
|---|---|---|
| `approve` | `{ id, note?: string }` | `note` is the edited cover note |
| `skip` | `{ id }` | |
| `find` | `{ role }` | Saves a search |

Settings: `role`, `resume`.

## money (Transactions)

No prerequisite.

| Query | Input | Result |
|---|---|---|
| `list` | `{ category?: string }` or `null` | `MoneyList`: month, limit, spent, category totals, payments. Amounts are numbers |
| `detail` | `{ id }` | `Payment` |

| Action | Input | Notes |
|---|---|---|
| `categorise` | `{ id, category }` | Rent, Groceries, Eating out or Transport |
| `add` | `{ payee, amount, category }` | |

Settings: `limit` (text holding a number above zero). Uncategorised payments are not counted in totals.

## resume

No prerequisite.

| Query | Input | Result |
|---|---|---|
| `list` | `null` | `ResumeList` |
| `detail` | `{ id }` | `ResumeDetail`, with the page's text |

| Action | Input | Notes |
|---|---|---|
| `use_for_new` | `{ id }` | Makes it the default |

Modules do not see each other, so Auto Apply's `resume` setting and Resume's default are separate.

## For hosts

`talaria_sandbox::engine(data_dir, platform, version, device_name)` builds the whole Sandbox engine, on the Mac and on Android. Call `Engine::on_change` to be told when to refresh and `Engine::shutdown` at quit. Pass `Caller::here(&engine)` to `api::dispatch` for the host's own window.

## Dev server

`make serve` answers `POST /call` with `{ "method": …, "params": … }` and serves `ui/dist`, on 127.0.0.1:47832. Success is status 200 with the result as JSON; failure is a 4xx or 5xx status with an `AppError` as JSON. Every call counts as this Mac's own.

A real `Link` stands in front of its engine, so the device methods work. It never runs Tailscale (access from browsers reports `not_installed`), and the pairing code shows the invented address 192.0.2.1, so a phone cannot find the dev server from it: pair phones with the Sandbox app. While a phone code shows, the link listens for phones on port 47421, or a free one if that is taken. `--reset` forgets paired devices too.
