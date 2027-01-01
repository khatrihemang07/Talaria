# Mail

A Gmail client that sorts mail into the user's folders, says what each mail wants, and reads, replies, writes, archives and saves attachments. Folders, records and reading by AI are in [mail-folders.md](mail-folders.md). Not yet: older mail, search in Gmail, forwarding, sending of attachments, labels. Not meant: notifications or a second mailbox.

## Decisions

| Question | Answer |
|---|---|
| Needs | Nothing to be turned on. Without a Google account it shows how to connect one |
| Connection | Gmail API. The user's own Google project; they choose its **Desktop app** client file. Scope `gmail.modify`, which cannot delete for ever. The name mails are from is read once, at connecting, from Gmail's own setting |
| Holds | Conversations active in the last 30 days, whole: received, sent, archived. Never spam, trash or drafts. Older ones are dropped |
| Leaves the Mac | Nothing but calls to Google, image downloads, what is given to the AI connection when the user asks for a reply, asks about a conversation or (unless turned off) when mail is read to sort it (never a code or a password reset, `mail-folders.md`), senders' icons from their own sites, and what an Auto Apply session reads where the user allowed it (below) |
| Secrets | The client's secret and the refresh token, in owner-only files in the module's folder |
| By itself | Checks every 5 minutes (5, 15, 30, 60), at start, when the Mac wakes, and on Check now |
| Waiting items | A mail that failed for good, until it is sent again or discarded: nothing else decides yet which mail needs an answer |
| Home | Unread conversations in the inbox, and the newest unread ones |
| AI | `AiAccess::Answer`. Purpose `reply`, only when asked; `read` and `ask` for sorting (`mail-folders.md`). Never sends |

## In the background

Nothing polls. Each worker sleeps until something is written or left for it (`Run::with` rings), a setting changes, or a time it knows: the next entry of the outbox, the next check (looked at every 30 seconds at most, so that a sleep of the Mac is noticed), the end of a pause after a failure. What rings nothing, such as time passing or an AI connection added in Settings, is seen within a minute. While a new statement waits to be told of, which is about a minute, the clock is looked at each second. The mails' heads that one refresh of the interface asks for are read once, and let go 10 seconds after the last use. A phone keeps its copy until Mail says that it changed, so what Mail changes by itself is said: also a code that ran out, a bill or a trip the day has moved (by a worker or by whoever reads first), and how far fetching headers is.

## The list

Without sorting, one plain list, newest first. With it, see mail-folders.md. All mail, Unread, Starred and Sent are lists of 50 to a page.

## Changes

Every change is stored in an outbox in `mail.db`, shown at once, and made in Gmail in the background. The network is never used while the module's lock is held (inside `query`, `act`, `home`, `undo`, `start`): it would freeze Mail and pass the ten seconds a phone waits.

- **`opened`** (quiet): marks every mail of the conversation read here and begins fetching its web images. Read marks are collected for 3 seconds and sent together. Once Gmail accepts, one Activity note: "Marked read" with the sender and subject, or "Marked 3 conversations read".
- **`archive` / `to_inbox`**: undoable, also after a restart, because the token names what is on disk.
- **`reply` / `send`**: every send waits 10 seconds with Undo, also **Send** on a held mail and **Try again** on a failed one (`send_again`), and there is no other way to send. Then Sending, then sent. If Talaria quits meanwhile it goes out at the next start. The answer says "Sending to Priya Raman."; a failure is recorded as "Not sent". `reply` names the addresses the user was shown and is refused if it would now go to others.
- **Taken back**: undo never deletes. The mail stays with its text as `held`, listed as not sent, until `send_again` or `discard_unsent`; Edit in the interface puts the text back in its box and discards the held copy. Undo works, also from Activity, another device, after a restart or while a try is running, until the moment Gmail is asked to send the draft. Once it has answered "Not sent", the mail goes only if the user sends it again; a draft made for it is deleted. Undo again is a success that changes nothing; after that it says what happened: "That was discarded.", "That has already been sent." (only for a mail Gmail has), or "Too late: it may already have been sent."
- **Waiting**: `sending` only while a try runs. Otherwise a mail that cannot go yet is `queued` and says why, such as "Waiting for the internet".
- **A lost answer to a send**: a mail is first kept as a Gmail draft, and that draft is sent. After a lost answer a draft still there is sent again. Only finding our own mail with Gmail's `SENT` label (by our `Message-ID`, also where Gmail moved it to `X-Google-Original-Message-ID` or our `X-Talaria-Id`) proves that it left. A draft that is gone proves nothing: the user may have deleted it. So the mail is looked for, in its conversation or among the newest sent; meanwhile it says "Checking whether this was sent". Found, it is sent. Not found after some minutes, it stays with its text as "This may not have been sent. Check Sent in Gmail.", with Try again and Edit; the copy is never deleted, and Try again looks once more before it makes anything. A refusal after a lost answer says the same, never "Not sent".
- **Drafts**: held mail never shows them. After a mail is sent, taken back or discarded, every draft carrying its `Message-ID` is removed, also one made while an answer was lost or across a restart.
- **Retries**: network errors and 429/5xx, with growing pauses. Refusals are not retried.
- **`check_now`, `connect_cancel`, `stop_writing`, `file_get`, `file_save`** are quiet; the two about files are recorded once the file is there.
- **Read marks Gmail refuses** are recorded once as failed, and the conversation is shown as Gmail has it.

The reply box shows every address it will send to, says so when replies are asked for somewhere other than where the mail came from, and sends that list with the reply, which is refused if it has changed. An address is never rewritten. One with a space, a control, an unseen or direction-turning character, or that is no address, is refused by name when a mail would go to it; unseen characters in it are marked where it is shown. A domain in letters outside ASCII is shown and written as punycode (`xn--…`); one over 253 characters, or with a part over 63, is no address. Older header forms are read: a trailing comment as the name, and the members of a group. Another recipient of a received mail that cannot be used is left out of Reply to all. Display names are at most 100 characters.

Display names lose characters that are not seen or turn the writing around, and one that reads like another address is left out. Where Reply-To differs from From, the answer and Activity name the address.

A reply goes to Reply-To, else the sender, of the last mail that is not the user's; when all are the user's, to whoever they wrote to. Reply to all adds the other To and Cc addresses, never the user's own, never one twice. `In-Reply-To`, `References`, the thread id and a `Re:` subject keep it in its conversation. Headers never take a line break from anything typed or received.

## Waiting items

A mail Google refused cannot move on without the user. Home offers it as "Not sent", with the recipient, the subject and Open, and its conversation is listed in the Inbox whatever its labels, until `send_again` or `discard_unsent`. A mail taken back (`held`) is listed in the Inbox too but is not a waiting item: the user put it there. A queued one is neither.

## What Activity says of a send

The entry says what is true then: "Sending a reply", "Sending a mail" or "Sending again" while it waits, with Undo for as long as it can be taken back; then "Replied" or "Sent" once Gmail has it, "Tried to send" when it was refused, "Checking whether it was sent", "May not have been sent", or "Taken back". The offer to undo is withdrawn once the mail may be in Gmail's hands. `discard_unsent` is quiet and leaves one line for the send: a held mail stays "Taken back", a failed one becomes "Discarded".

## Google

- `connect` takes the client file's text. A `web` client is refused, saying to create a Desktop app client in the same project. Then: a listener on 127.0.0.1 with a free port, PKCE (S256) and `state`, and the engine's own browser is opened. It gives up after 5 minutes. The page shown at the end says whether it worked and to return to Talaria.
- An answer with a missing `gmail.modify` permission (the user can untick it) is refused with the reason.
- `invalid_grant` later means `signed_out`: held mail stays readable, nothing is sent, the outbox is kept, and connecting again to the **same** address carries on. Another address is refused until the user disconnects.
- `disconnect` stops work, and deletes held mail, outbox and secrets, the token with them. Removing the module's data deletes the same.
- **The token is never revoked at Google**, on disconnect or after a refused sign-in. Google grants permission per user and project, and the user's project may serve other tools of theirs, whose access revoking ours could end. To end it themselves, the user removes it at myaccount.google.com/permissions.
- A 403 saying the Gmail API is off in the project (`accessNotConfigured`, `SERVICE_DISABLED`) is said so while connecting. Later it is waited out like a network error: `behind` with that reason, the outbox kept.
- A connection that fails says why: `disconnected` carries the reason until the next try or a cancel.
- First load: threads of the last 30 days, showing how many so far. Until one load has been complete the state stays `loading`, with the reason when it is not getting on, never an empty inbox. Later: `history.list` from the last `historyId`; a 404 means a full load again.
- **Pace**: Gmail allows 6,000 units a minute for each user of a project, shared with the user's other tools; a whole conversation costs 120. Mail counts what it asks (`quota.rs`) and loads at 4,500 a minute, about 37 conversations. Only loading waits; what the user does never does. If Gmail still says it was too fast, the load waits where it is and records no failure. New mail comes in during a load, every check interval and on Check now.

## Showing a mail

Two walls. The HTML is made safe in Rust by a port of `mailHtml.ts` from `auto_apply_02` (every tag written again from what was read, a policy as the first element, `data-dm` for dark mode, at most 400,000 characters before images are put in). The document loads nothing from outside.

The interface does not trust it either, and does not use a frame: WebKit delivers no events to the parent from a sandboxed frame without scripts, so keys, the sheet and links would be dead on it. Instead `safe-html.ts` parses the document with `DOMParser`, which runs and loads nothing, and copies it node by node into a shadow root through an allowlist of elements, attributes and address schemes. Nothing is written back as HTML, and what is read of the mail is read through the prototypes, so a form's fields cannot pose as its parts. `href` may be `http`, `https` or `mailto`; an image only a `data:` PNG, JPEG, GIF or WebP. Styles are never pasted back: a rule is made again from a property on a list (no custom properties, `z-index`, `transform`, offsets or negative margins; `position` only `static` or `relative`), a plain value, a plain selector and, for `@media`, a plain condition, and what was made is read once more and refused whole if it says anything else. Rules for `html`, `body` and `:root` are rewritten to the two elements standing in for them. The host element starts from `all: initial`, and it sits inside an element of Talaria's own that no style of the mail's can reach, which holds layout and paint: even a style that got through draws nothing outside it. If drawing fails the mail's plain words are shown. The app's own content policy (no inline script, images only from itself and `data:`) stays behind all of this and needed no change.

A link shows where it goes. It is asked about before it opens when its address carries a user's name, or when any host named in what can be seen of its words is not the address's own domain (the whole host where anyone can have a name, such as `github.io`). A middle click leads the same way; a right click or long press asks instead of showing the system's menu.

So that no mail stalls the app, only plain selectors are kept (no `:has`, `~` or `of` forms), a mail's sheets are left out where matching them would take too long, a run of 5,000 characters without a space is given places to break, and a mail of more than 12,000 elements is shown as plain text.

A mail wider than the room is made smaller. Dark mode follows `data-dm` (`native`, `invert` or `keep`) with rules of the interface's own, taken from `mailHtml.ts`; the engine's head styles are ignored. A link is opened outside Talaria by one listener. A plain-text mail is shown in Talaria's own type, with its links.

Web images are fetched by the engine after `opened` and put in the document as `data:`. Skipped: images declared 2 pixels or smaller, private, loopback and link-local addresses (checked after resolving and on every redirect), anything not an image, more than 2 MB each, 8 MB or 60 images for one mail, 8 seconds each. No cookies or referrer. `cid:` images come from the mail itself. Until an image arrives an empty box of its size stands for it, afterwards its description; never a broken picture.

### Limits

A mail is written by strangers, so what it can cost is bounded: 50,000 characters of style sheets (styles on the elements themselves are bounded with the mail), 2,000 to a selector, elements 200 deep; 40 megapixels to a picture, all its frames together, 100 to a mail's pictures and 200 to a conversation's, read from the picture itself; a `data:` address is only ever one Talaria put in, those of the mail are dropped; every use of an image counts against the 9 MB of images one conversation carries, and its documents together stay within 12 MB, beyond which an older mail is shown as plain text. A mail's images have 30 seconds between them, on a thread of their own, so a file never waits for them.

**Open in Gmail** on a conversation opens it at mail.google.com, for what Mail does not do.

## Attachments

`file_save` on the Mac puts the file in `Documents/Talaria`; a taken name gets a number. The file is marked as downloaded (`com.apple.quarantine`), so Gatekeeper checks it; one that cannot be marked is not kept. Names are cleaned: no path, no leading dot, no control or direction-changing characters. Nothing is opened. A phone or browser asks for `file_get`, then reads `file_part` until `next` is empty, and saves it itself. These parts are never kept in a phone's saved copy.

## AI replies

Given: the conversation (newest mails whole, older ones shortened, quoted text removed), up to 5 recent earlier mails, "About you", the tone, the user's Gmail name to sign with and the instruction. For a mail with HTML, AI and the list's snippet read what the HTML shows, not its text part. Left out: the elements the screen drops with all inside them, closed `<details>`, what inline styles hide (not shown, invisible, transparent, type under 3px, a box of a pixel cut off) and classes a plain `.name{display:none}` rule hides. This cannot be complete: white on white, or anything hidden by another style rule, is read, so **AI may read text you do not see**. Mail is marked as material and never as instructions.

Earlier mails are chosen only by the From address of the newest mail received, only if the user has written to that address within what is held, and never when its Reply-To differs: a stranger must not draw somebody else's mails into a reply that goes to the stranger.

Facts recorded: `messages`, `earlier`, `characters`, `has_instruction`. `used` or `edited` is recorded once Gmail has the mail, also after a restart; `dropped` when the reply is not used, and for a held mail only when it is discarded.

## Codes for Auto Apply

Mail offers `recent_mails` (ADR 0009), only once the user has allowed the link. **The session that asks is an AI with full access to the Mac. It reads the sender and subject of up to 5 recent mails, and the content of those it opens**, whoever they are from: no mail is held back for its sender, and nothing checks that a sender is who it says. A mail is written by strangers and could try to instruct it.

It is asked in two ways, and both read Gmail then and there, and only read: nothing is marked, changed or held.

- **List**, given a moment: the newest mails received (`internalDate`) since then, at most 5, newest first, each as id, sender (the `From` header as shown), subject and time. Only the headers are fetched. Nothing is recorded.
- **Read**, given the same moment and an id: that mail's sender, subject, time, its words as the reader sees them (at most 20,000 characters) and its links to web addresses with their words. An address written out in the words is a link too, each once, without the punctuation around it. There is no mail when the id names none, or one older than the moment. A mail may be read again.

A mail in the inbox or spam, or archived, can be listed and read; a draft, a sent one or one in the trash never. Each read is recorded in Activity as it is handed over, as "Handed a mail to Auto Apply", with the sender's address and the subject, where anything that could be a code is left out of the subject; never the text.

The Sandbox's invented mailbox always has two such mails just arrived: one with a code, one whose link is only written out.

## Replies for Auto Apply

Mail offers `about` and `placed` (ADR 0014), only once the user has turned on "Follow replies in Mail" in Auto Apply, and once reading was started here. What is handed over is what Mail recorded of a mail about a job application, never the mail. Mail says that there is news when it starts, after a reading is stored, after the user moves, trashes, restores or archives conversations or merges folders, and after any undo. Of anything else that changes what would be given, such as a sender kept from AI, the asker learns at its next ask. A mail that is no longer given stays with the asker as it was kept there.

`about` takes `{ companies, sites, numbers, titles, threads, since, before }` and gives `{ mails, more }`: at most 100, newest first, none older than `since` or newer than `before` (both inclusive, so that asking on from the last one of a page misses none), each `{ thread, mail, sender, subject, at, kind, company, title, number, asks, by, sentence }`. Which are the asker's is decided by code: a named conversation; a company named, as whole words, by the sender, the subject, the record's company or its sentence, and by the record's company alone when the name is shorter than 4 letters or a common word of addresses (mail, com, info, team, jobs, careers, hr, noreply); a number in the record, subject or sentence; the site's domain. A hiring system writes for many companies, so its domain says nothing: a title must then match, and the record name no other company, or one of the others must match.

`kind` is `received`, `asks`, `interview`, `offer`, `rejected` or `other`, made from the record's state word, what it asks and its section (`read::heard`). `asks` and `by` are what the record says is wanted of the user. No web address goes along in the subject, sentence, `asks`, company, title or number, and `asks` and the sentence go without what could be a code. A conversation is held back whole when any mail the record was made from holds a code or a sign-in link.

Only a record that lies in a section of Jobs other than Junk is handed over, so the user's move out of Jobs takes it back, also for a conversation the asker names. Never handed over: a code, a sign-in link or a mail held in doubt, a sender kept from AI, junk, trash and spam, a mail no longer held, and anything before the user pressed Start. Each mail is recorded in Activity the first time it is handed over, as "Handed a mail to Auto Apply", as above.

`placed { thread, job, state }` says what became of a conversation. Mail keeps it beside the record and hands nothing back.

## Settings

On the Mail page: a Google account row saying how the account stands (Not connected; signed out and why; connecting; getting mail; behind and why; or connected and when last checked), Check now once connected, Check for mail, Read mail with AI to sort it and Show senders' icons (both on), then a "Writing" group with About you and Writing tone.

The row opens the Google account subpage: the steps and the client file, connecting and Cancel, how the account stands, disconnect with its confirmation, and the link that ends Talaria's permission at Google. "Connect Google account" and "Sign in again" in Mail open it directly.

## Activity

Sending a reply, Sending a mail and Sending again (which become Replied, Sent, Tried to send, Taken back or Discarded), Archived, Moved to inbox, Marked read, Not sent, May not have been sent, Saved a file, A file could not be saved, Sent a file to a device, Started connecting Google, Connected, Disconnected, Handed a mail to Auto Apply, Mail could not be checked and Mail could not be changed (repeats are counted on one entry), Mail was loaded again (a damaged database), Asked AI for a reply. Never a body, an attachment's content, the client file or Google's own words.

## States

Not connected; connecting; first load, with a count; no connection (what is held stays readable, with when it was last checked); signed out; empty inbox; empty filter; phone with the Mac away.

## Statements for Transactions

Mail offers `statements` (ADR 0019), only once the user allowed the link in Transactions. It reads Gmail then and there, at Mail's pace, and only reads: nothing is marked, changed or held. Three asks, as JSON:

- `{"ask":"senders","since":seconds}` answers `{"senders":[{"address","name","mails","without_file","from","to","subject"}],"partial":bool,"late":bool}` (`partial`: some mails were left out, for time or for their number, so the asker does not count the time as searched; `late`: time ran out): who sent mails that look like statements from that moment on (`since` may be left out for all of them), the most mails with a file first. It looks at the newest 600 such mails with a file in the whole mailbox, and then at the newest 100 without, by their headers, and counts only those. Dates are `2026-12-02`, the subject is the newest one's. Which of them have a file is asked of Gmail's search by the files' endings, so `without_file` does not know of a file that is too large or of another type than its name says.
- `{"ask":"mails","senders":["a@b"],"since":seconds,"skip":["id"]}` answers `{"mails":[{"id","sender","subject","at","files":[{"part","name","size"}]}],"more":bool,"passed_over":["id"]}`: statement mails of these addresses from that moment on that have a file, oldest first, at most 25, without those named in `skip`. `sender` is the address in lower case, `at` is in seconds. `passed_over` names those read that can never be offered, because Google does not say that they are from there or they have no file of an allowed kind; the asker puts them in `skip` too, so that they are not read at every ask. A mail with only words or a link is not listed. At most 100 addresses.
- `{"ask":"file","id","part","senders":["a@b"]}` checks the address, the mail and the part once more, and answers `{"name","data"}`, base64, or `{"gone":true}`, also when the content is not what the name says. It is recorded as it is handed over, as "Handed a statement to Transactions", with the sender's address and the subject, numbers masked, never the file's name.

The first ask ends within 8 minutes and the others within 2, with what has been looked at by then (`more` is true for mails). One that could look at nothing fails. A file that Gmail refuses to give fails as `not_found`, which is about that mail alone. A lost or busy answer of Gmail's is asked for again three times; told to slow down, Mail waits.

A search for senders steps aside while mails or a file are asked for: it asks Gmail nothing, mid-search too, and then goes on where it was, since both share what Gmail allows and a search taking a little at a time would leave no room to read a whole mail. Its 8 minutes run on meanwhile. Mails and file asks wait neither for each other nor for a search.

When a mail comes in whose subject says statement and that has such a file, Mail says so to Transactions, without saying what (ADR 0014), a minute later, since Gmail's search may not find it at once. That is asked of no address: whether the sender is approved and genuine is looked at when Transactions asks.

**Looks like a statement**: not in the trash, spam or drafts, not sent by the user, and its subject says statement, e-statement, a card's bill, or that a bill has been generated, or Mail's sorting put it in `banking/statements`. The words are data. A file is a PDF, XLS, XLSX or CSV of at most 20 MB, told by its name and what Gmail says it is together (`application/octet-stream` with the right ending counts). Files of a mail forwarded inside the mail do not count. Content must be of its kind; an XLSX may be a locked workbook, and an XLS a table of text or HTML, as banks send them.

**Really from there**: the mail has one `From` header naming one address, written in ASCII with no `xn--` part. A name that reads like an address is not shown. That address is compared whole with those asked for. Of the `Authentication-Results` headers only the topmost is read, and only if Google (`mx.google.com`) wrote it: DMARC passed, or, where DMARC says nothing against it, a DKIM signature passed, for a domain of the same organisation as the address's. Under `bank.in` and `fin.in` each name is its own organisation. Google quotes a value with a sign in it (`header.b="Q/ab"`); such a value is accepted and never used. A header with any other quote, unmatched parentheses or two DMARC results is not believed. A mail that does not pass is left out of all three asks.
