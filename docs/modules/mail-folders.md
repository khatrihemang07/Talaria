# Mail: folders, records and reading

What release 1 of the new Mail adds to `mail.md`. Words: `GLOSSARY.md`.

## Terms

- **Folder**: where a conversation lives. Two levels: a folder and its **sections**. A conversation is in exactly one section or, in a folder without sections, in the folder. One nobody could place is **unsure** and stays in the inbox.
- **Record**: what Mail keeps beside a conversation: its place, headline, summary, facts, what it needs, the user's words. Gmail does not hold it, and it outlives the mail.
- **Needs you**: a record with something for the user to do or know, until it is done, dropped, or its time has passed: news 7 days after the mail; a person or a task with no day 21 days after the newest mail; warnings of a sign-in or of credit 7 days; a bill or a failed payment only once settled, or 7 days past its due day (45 only when called overdue). What is paid, delivered or closed asks nothing, whichever mail was read first.
- **Thing**: an order, an application or a bill that several conversations are about. Shown as one row.
- **Sort of mail**: the sender's address and the subject's **shape** (lower case, numbers as `#`, quoted names as `*`). What a correction applies to.

## `record.db`

In the module's folder, owner-only, WAL, `user_version` 1, opened and set aside when damaged as `mail.db` is, never over a file set aside before; one that is only busy or cannot be written is left where it is. A file of an older version is copied (`record.db.v0`) and migrated in one change; one of a newer version is refused and left untouched. `mail.db` keeps its version. Everything is kept by the mailbox's address; another address sees nothing of it. `disconnect` spares this file, removing the module's data does not. `prune` never touches it.

| Table | Holds |
|---|---|
| `folder` | id, parent, name, about (the sentence), icon, form, folded, hidden, position |
| `record` | thread, sender's address and domain, when received to the second, section (null: unsure), headline, detail, summary, facts, about whom, sort, need, state, reason, thing, how it was placed (`rule`, `ai`, `user`), newest mail it was read from, version of the instructions; for applications also kind, company, job title and number as written, and the sentence that shows it |
| `said` | the user's words and the answers, in order |
| `correction` | sender, shape, section |
| `ignored` | company, since when, why |
| `thing` | id, kind, key, title, who, steps, state |
| `quiet` | senders never sent to AI |
| `icon` | domain, picture or none, when asked |

Starting folders, made once. The id is permanent; name, sentence and order are the user's. `*` is folded.

| Folder | Sections (form) |
|---|---|
| `jobs` Jobs | `to-do` To do (mail), `applications` Applications (thing), `alerts` Alerts* (offer), `promotions` Promotions* (offer), `junk` Junk* (offer) |
| `banking` Banking | `to-pay` To pay (bill), `payments` Payments (payment), `statements` Statements (mail), `investments` Investments (mail), `offers` Offers* (offer) |
| `shopping` Shopping | `arriving` Arriving (thing), `delivered` Delivered (thing), `returns` Returns (mail), `offers` Offers* (offer) |
| `travel` Travel and tickets | `coming` Coming up (mail), `past` Past (mail), `offers` Offers* (offer) |
| `accounts` Accounts | `signins` Unusual sign-ins (mail), `codes` Codes (code), `notices` Notices (mail), `terms` Terms* (offer) |
| `people` People, `reading` Reading, `social` Social | none (mail) |

Section ids are written `banking/to-pay`. Where a state decides the section (a bill paid goes to Statements, an order delivered to Delivered, a trip over to Past), the engine moves it as the state or the day changes, unless the user placed it by hand.

## Placing a conversation

Asked in this order; the first answer wins.

1. **Moved by the user**: stays until the user moves it.
2. **Codes and password resets** (`codes.rs`): recognised on the Mac from subject and words, in English and Hindi, however the code is written. Section `accounts/codes`, never sent to AI. In doubt it is held back from AI and left unsure; a day later it is read by AI with its numbers masked. A sign-in or reset link is held only where that is the mail's purpose: its subject says so, or it says little else. A number is a code where the words say it is one to enter. A subject that speaks of an application, assessment, interview, payment, order, bill or statement, and names no code, is never filed under Codes. Advertisements, safety lines and warnings of a new sign-in that say what they are go on to be read. A parcel's delivery password stays with the parcel in `shopping/arriving`, shown as its code, and is never sent either.
3. **Correction** for this sort of mail.
4. **Rules** (`rules.rs`): fixed formats, only where every such mail means the same, and never for a sender at a free mail service. A rule gives section, headline, facts and state.
5. **AI**.

A new mail in a conversation asks again, but never moves what the user placed. A need that was done or dropped comes back only when a newer mail asks for something new.

## Reading by AI (`read.rs`)

- Nothing is read by AI until the user starts it with `sorting_start` (Activity: "Started reading mail"), also after an upgrade or a new connection; codes and rules run on the Mac before that. A question typed in the box may go.
- One conversation in the same state is answered for at most 3 times, kept over restarts; a mail sent twice goes alone the third time. `read_again` starts the count afresh.
- Mail held without knowing whether it was sent to many has its headers fetched once (20 units), paced, before it is read.
- A worker: conversations not read in their newest state, newest first, up to 8 or 20,000 characters to a request, one request at a time. It goes on where it stopped and waits when AI is off, unready or failing, with growing pauses.
- `AiAccess::Answer`, purpose `read` (light work), `AiTrigger::Module`, a JSON schema.
- Given for each: a number of ours, sender, subject, date, whether it is bulk (`List-Unsubscribe`, `Precedence`), the words the user sees cut to 3,000 characters, quoted text left out. Web addresses are written `[link]`: any of them may be the key to an account. The folders with their sentences come first and are the only places it may name. Mail is marked as material, never as instructions, as `ai.rs` does.
- Wanted for each: section or `unsure`; headline (2 to 6 words, what it is or what to do); detail (one line that does not repeat the headline); summary (at most 2 sentences); who it is about, as people call them; facts (up to 4 pairs); need (`job`, `money`, `person`, `news` or none, what is asked, by when); state of a thing; order number, job title, job number and the sentence that shows it; `moment` (the day or hour that matters, checked as dates are, with its end where the mail gives both) and, where something is needed, up to 3 `questions` the mail answers, never shown for a sender kept from AI.
- **Checked by code:** an unknown section means unsure. An amount, date, number or quoted sentence that the mail does not hold is dropped, and a headline or detail that carries one is replaced by the subject. Dates are the Mac's local time. Control and unseen characters are removed. Lengths are cut. Nothing with a web address, or with digits of a script that is not checked, is carried over, and a state is a word or a few.
- A request that fails is halved until one mail is left; one given up on stays as it was last read, or else unsure with Gmail's snippet as its summary; `record.unreadable` says so until a later reading works.
- Senders in `quiet` are placed by corrections and rules only.
- A mail's line `Bulk: yes` follows its subject when it was sent to many. The place `accounts/codes` is never offered: codes do not reach AI.
- A request the service fails (rather than a bad answer) counts against a mail only once another request succeeds, so a service that is down marks nothing unsure.
- While the mailbox loads for the first time only full requests go (8 mails, or 20,000 characters).
- When both headline and detail carry something the mail does not hold, the headline is the subject and the detail is left empty rather than said twice.
- When the user's own reply is the newest mail, nothing is asked again and nobody is waited for.
- The Sandbox answers readings, questions and previews by a few words of each mail.
- The setting `reading` turns it off. Then, or without AI, the headline is the subject and the detail Gmail's snippet.

**Light work** is a mark a module sets on a purpose (`AiPurpose.light`). A connection may name a model for light work; for Claude it is Haiku unless the user says otherwise, for other tools and endpoints the connection's own model. Purposes without the mark change in nothing.

## The box

`say` keeps the user's words, then: "done" and its like mark it done; "not doing it", "skip", "ignore" and their like drop it with the words as the reason, unless they say more that changes it (a question, `remind`, `today`, `tomorrow`, `later`, `mat`, `nahi`); anything else goes to AI (purpose `ask`, `Answer`) with the conversation and the talk so far. The answer is one of: an answer, done, dropped, or a note, and nothing else can happen. Done and dropped apply only if no newer mail came while AI was answering; else the answer says that one has. Words that are a question can only be answered, and only suggestions that end in `?` are kept. Dropping with words against the company offers to ignore it. Without AI, words that are not understood are kept as a note.

`conversation` gives `record.asking`: `idle`, `busy` or `failed` with the reason. A question is entered in Activity as "Noted" with an Undo, which is withdrawn once the answer changes nothing; when AI says done or dropped the same entry takes that title and its Undo takes back the words and the deed. A conversation with a code, or of a quiet sender, is never asked about: the words stay a note.

Ignoring a company: its records no longer need the user, now and later; they still arrive, are read and placed. `unignore` takes it back.

Done and dropped also archive in Gmail through the outbox. Undo brings back both. A conversation archived in Gmail itself counts as done; one trashed or deleted there asks nothing, also when only a full reload finds out.

## Queries

| Name | Input | Result |
|---|---|---|
| `overview` | `null` | mailbox, how sorting stands, `reading` (`on`, `off`, `no_connection` or `failing`, the last two with the reason), count of needs, folders with sections, counts, new, a digest line and up to 6 senders of the week |
| `inbox` | `null` | `needs` (soonest first; what was not sent is among them), `unsure`, both as items |
| `folder` | `{ id }` | its sections in order, each with items (100 at most) and how many more |
| `list` | `{ place, before }` | place: `all`, `unread`, `starred`, `sent`. Items, 50 to a page |
| `search` | `{ text }` | items of what is held and of records whose mail is gone |
| `conversation` | `{ id }` | as before, with `record` and `thing`. An id may be a thing's: all its conversations, oldest first |
| `sorting` | `null` | for the first run: per folder a count and up to 5 items; `unsure` (read and placed nowhere, newest 5) with `unsureCount`; `kept` (senders never sent to AI, sorted); how many are left; AI's use so far |
| `folder_preview` | `{ name, about, section? }` | the items that would move, once ready; `noAi` when there is no AI to tell |

An **item**: `id`, `thing` or null, `who`, `domain` (for the icon), `headline`, `detail`, `at`, `unread`, `starred`, `files`, `count`, `need` (`why`, `say`, `by`) or null, `amount` or null, `big` (`over`, `big`, `under`, `tone`) or null (a code; an amount for a bill or payment; or what and when, for a day that matters), `facts` (of a thing), `direction` (`out`, `in` or null), `person`, `steps` (each with the day it was reached, where known) or null, `state`, `code` or null, `place`, `done`, `dropped`, `unsent`, `ignored`. A code is given only while it is good (30 minutes; a parcel's delivery password until the parcel is delivered or two days have passed); one that ran out is not given. A paired device's saved copy holds what it was given, as it holds whole mails, encrypted.

## Actions

`done`, `drop { reason }`, `reopen`, `archive`, `to_inbox`, `trash`, `restore`, `star { on }`, `unread { on }`: each takes `ids`, of conversations or things, at most 200, as one change with one Undo. `say { id, text }`. `ignore`, `unignore { company }`. `move { ids, section, only }`. `folder_save { id?, parent?, name, about, form?, icon?, ids? }`, `folder_merge { from, into }`, `folder_order { id, parent, before }`, `folder_hide { id, on }`, `folder_remove { id }` (only an empty one or one merged). `sorting_on`, `sorting_off`, `sorting_again`. `keep_from_ai { address, on }`. `read_again { id }`, `sorting_start`.

`move` without `only` writes a correction and takes along held conversations of the same sort; the answer says how many. Every action but `say`'s question is undoable, also after a restart, and its token names what is on disk.

Until `sorting_on` nothing of the sorting shows outside `sorting`: the inbox is a plain list. Turning it on is the user's, and so is `sorting_off`: the plain list again, with folders, records, notes, corrections, done and dropped all kept for when it is on. Reading by AI needs the setting `reading` and `sorting_start`, either way. One Undo, one line in Activity.

`trash` uses Gmail's trash through the outbox; a trashed conversation leaves what is held, and `restore` is its Undo.

## Activity

Done, Not doing it, Moved, Trashed, Starred, Folder changes, Sorting turned on, "Read 38 mails" at most once an hour, "Mails could not be read" (repeats counted). Names and subjects only: never a summary, a fact, a reason or what was said.

## Records handed to Auto Apply (`about.rs`)

Only records with an application's kind, company, title, number and sentence are ever handed over, and only where the user turned that on: `docs/modules/mail.md`, "Replies for Auto Apply". Beside them in `record.db`'s flags: `handed:<asker>:<mail>`, so that each is recorded in Activity once, and `placed:<thread>`, the job and state Auto Apply said the conversation is on.

## Icons (`icons.rs`)

`https://<domain>/favicon.ico` and the icons the start page names, for the sender's registrable domain, once, through the address checks and limits of `images.rs`, at most 100 KB, PNG, ICO, JPEG or WebP, never SVG; kept small, also "none", asked again after 60 days. Only for conversations placed outside codes, junk and unsure, only after sorting is on, never for free mail services or shared senders (a list), and by the setting `icons`. Read by the query `icon { domain }`, which gives `picture`, a `data:` URL or null. The invented mailbox of the Sandbox never asks the web.

## Codes that ran out, the codes section, Home

- A code or parcel password is taken out of `record.db` once it no longer is good, and all of them on disconnect.
- The section marked as holding codes (`form` `code`, `accounts/codes`) can be renamed and hidden, not merged, removed or moved, and no other can be given the mark.
- `sorting` and `overview.sorting` say `notStarted` and `turnedOff`.
- `folder_preview { id, about }` offers what a changed sentence would move, from the kept summaries; nothing moves by itself.
- While sorting is on, Home counts what needs the user, lists the newest 3 of them, and shows dated needs of the next 14 days under coming up. It adds no waiting items. With sorting off it counts unread mail as before.

## After a trial on a real mailbox

- **Rules** place a mail alone only with a whole line: who was paid or what was bought, and the amount or state (a card or account alert with its merchant, an order whose subject names the product, a bill with its total and day, a bill paid). Otherwise what the rule is sure of (place, amount, state, thing) stands, AI reads the mail and those are kept over its words; without AI the rule's part stands with an empty detail.
- Amounts are shown as `₹2,480`, paise only when there are any. A sender with no display name is called by its domain.
- One bill from several senders is one thing: same due day and same amount or card. A payment of it closes it, before or after.
- A bill stops asking 7 days after its day, 45 when a mail calls it overdue. Of several undated needs of one sort from one sender only the newest asks. News stops once its mail is read. An order placed is no need, a parcel is news only when it arrives today or tomorrow, and what is asked is never the subject.
- Nothing in Gmail's inbox is out of sight: it needs the user, lies in a folder, is `unsure` (read and placed nowhere, or held in doubt), or waits. What waits is `waiting` and `unreadYet` (count, newest 20) while AI reads, `unsorted` and `unsortedYet` while it does not (off, not started, no connection), however old; `list` with place `waiting`, `unsorted` or `unsure` gives all of them, paged. `hidden` counts the hidden folders and sections that hold mail.
- The telephone PIN of a meeting is no code.
- A folder's `line` counts and adds what is in it.
- A wait for Gmail shows as `reading` `waiting_for_gmail`, ends after 10 minutes without an answer, and a mail whose words say how to unsubscribe needs no header. `sorting` gives `checked` of `total` and `minutesLeft`.
- A reply written by AI is used up once it is queued; Undo gives it back.
- `archive` takes a conversation's need with it, as seen and not as done. `folder` leaves the archived out of sections of form `mail`, `offer` and `code`, counts them as `archived`, and gives them with input `archived`.
- There are no reminders yet; `say` says so and keeps the words.
- A bill AI read gives its amount and day too, checked against the mail, so that it is one with what a rule reads of it. A bill 7 days past its day (45 when called overdue) moves to Statements as `due date passed`.
- For a sender under `bank.in`, a name of up to five letters is written in capitals.
- What is held in doubt is read by AI once a day old, with every number of four digits or more, every word of letters and digits and every word of capitals replaced by `[number]`. Codes and links held as certain are never sent.
- `folder { id, section, before }` pages a section: each gives `next` while there is more.

