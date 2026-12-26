# Mail

A small Gmail client: read, reply, write, archive and save attachments, with a reply written by AI when asked. It is not a full mail program: no forwarding, labels, sending of attachments, search in Gmail, notifications or second mailbox.

## Decisions

| Question | Answer |
|---|---|
| Needs | Nothing to be turned on. Without a Google account it shows how to connect one |
| Connection | Gmail API. The user's own Google project; they choose its **Desktop app** client file. Scope `gmail.modify`, which cannot delete for ever. The name mails are from is read once, at connecting, from Gmail's own setting |
| Holds | Conversations active in the last 30 days, whole: received, sent, archived. Never spam, trash or drafts. Older ones are dropped |
| Leaves the Mac | Nothing but calls to Google, image downloads, and what is given to the AI connection when the user asks for a reply |
| Secrets | The client's secret and the refresh token, in owner-only files in the module's folder |
| By itself | Checks every 5 minutes (5, 15, 30, 60), at start, when the Mac wakes, and on Check now |
| Waiting items | None: nothing decides yet which mail needs an answer |
| Home | Unread conversations in the inbox, and the newest unread ones |
| AI | `AiAccess::Answer`, purpose `reply`, only when asked. Never sends |

## The list

One row per conversation, 50 to a page, newest first. Filters: Inbox (first), Unread (in the inbox), All mail.

## Changes

Every change is stored in an outbox in `mail.db`, shown at once, and made in Gmail in the background. The network is never used while the module's lock is held (inside `query`, `act`, `home`, `undo`, `start`): it would freeze Mail and pass the ten seconds a phone waits.

- **`opened`** (quiet): marks every mail of the conversation read here and begins fetching its web images. Read marks are collected for 3 seconds and sent together. Once Gmail accepts, one Activity note: "Marked read" with the sender and subject, or "Marked 3 conversations read".
- **`archive` / `to_inbox`**: undoable, also after a restart, because the token names what is on disk.
- **`reply` / `send`**: wait 10 seconds, during which undo takes the mail back; then Sending, then sent. If Talaria quits meanwhile it goes out at the next start. The answer says "Sending to Priya Raman."; undo hands the text back through the interface's drafts. A failure is recorded as "Not sent", and offers `send_again` and `discard_unsent`.
- **A lost answer to a send**: a mail is first kept as a Gmail draft, and that draft is sent. Gmail deletes a draft as it sends it, so after a lost answer a draft still there is sent again, and one that is gone was sent: the mail is then found in its conversation and never written again. A lost answer to making the draft is settled by looking for it among the drafts; one left over does no harm. Held mail never shows drafts.
- **Retries**: network errors and 429/5xx, with growing pauses. Refusals are not retried.
- **`check_now`, `connect_cancel`, `stop_writing`, `file_get`** are quiet.

The reply box shows every address it will send to, says so when replies are asked for somewhere other than where the mail came from, and sends that list with the reply, which is refused if it has changed. A reply goes to Reply-To, else the sender, of the last mail that is not the user's; when all are the user's, to whoever they wrote to. Reply to all adds the other To and Cc addresses, never the user's own, never one twice. `In-Reply-To`, `References`, the thread id and a `Re:` subject keep it in its conversation. Headers never take a line break from anything typed or received.

## Google

- `connect` takes the client file's text. A `web` client is refused, saying to create a Desktop app client in the same project. Then: a listener on 127.0.0.1 with a free port, PKCE (S256) and `state`, and the engine's own browser is opened. It gives up after 5 minutes. The page shown at the end says whether it worked and to return to Talaria.
- An answer with a missing `gmail.modify` permission (the user can untick it) is refused with the reason.
- `invalid_grant` later means `signed_out`: held mail stays readable, nothing is sent, the outbox is kept, and connecting again to the **same** address carries on. Another address is refused until the user disconnects.
- `disconnect` stops work, and deletes held mail, outbox and secrets, the token with them. Removing the module's data deletes the same.
- **The token is never revoked at Google**, on disconnect or after a refused sign-in. Google grants permission per user and project, and the user's project may serve other tools of theirs, whose access revoking ours could end. To end it themselves, the user removes it at myaccount.google.com/permissions.
- A 403 saying the Gmail API is off in the project (`accessNotConfigured`, `SERVICE_DISABLED`) is said so while connecting. Later it is waited out like a network error: `behind` with that reason, the outbox kept.
- A connection that fails says why: `disconnected` carries the reason until the next try or a cancel.
- First load: threads of the last 30 days, showing how many so far. Later: `history.list` from the last `historyId`; a 404 means a full load again.

## Showing a mail

Two walls. The HTML is made safe in Rust by a port of `mailHtml.ts` from `auto_apply_02` (every tag written again from what was read, a policy as the first element, `data-dm` for dark mode, at most 400,000 characters before images are put in). The document loads nothing from outside.

The interface does not trust it either, and does not use a frame: WebKit delivers no events to the parent from a sandboxed frame without scripts, so keys, the sheet and links would be dead on it. Instead `safe-html.ts` parses the document with `DOMParser`, which runs and loads nothing, and copies it node by node into a shadow root through an allowlist of elements, attributes and address schemes. Nothing is written back as HTML, and what is read of the mail is read through the prototypes, so a form's fields cannot pose as its parts. `href` may be `http`, `https` or `mailto`; an image only a `data:` PNG, JPEG, GIF or WebP. Styles are never pasted back: a rule is made again from a property on a list (no custom properties, `z-index`, `transform`, offsets or negative margins; `position` only `static` or `relative`), a plain value, a plain selector and, for `@media`, a plain condition, and what was made is read once more and refused whole if it says anything else. Rules for `html`, `body` and `:root` are rewritten to the two elements standing in for them. The host element starts from `all: initial`, and it sits inside an element of Talaria's own that no style of the mail's can reach, which holds layout and paint: even a style that got through draws nothing outside it. If drawing fails the mail's plain words are shown. The app's own content policy (no inline script, images only from itself and `data:`) stays behind all of this and needed no change.

A link shows where it goes. One whose words name another host, or whose address carries a user's name, is asked about before it opens.

A mail wider than the room is made smaller. Dark mode follows `data-dm` (`native`, `invert` or `keep`) with rules of the interface's own, taken from `mailHtml.ts`; the engine's head styles are ignored. A link is opened outside Talaria by one listener. A plain-text mail is shown in Talaria's own type, with its links.

Web images are fetched by the engine after `opened` and put in the document as `data:`. Skipped: images declared 2 pixels or smaller, private, loopback and link-local addresses (checked after resolving and on every redirect), anything not an image, more than 2 MB each, 8 MB or 60 images for one mail, 8 seconds each. No cookies or referrer. `cid:` images come from the mail itself. Until an image arrives an empty box of its size stands for it, afterwards its description; never a broken picture.

## Attachments

`file_save` on the Mac puts the file in `Documents/Talaria`; a taken name gets a number. The file is marked as downloaded (`com.apple.quarantine`), so Gatekeeper checks it; one that cannot be marked is not kept. Names are cleaned: no path, no leading dot, no control or direction-changing characters. Nothing is opened. A phone or browser asks for `file_get`, then reads `file_part` until `next` is empty, and saves it itself. These parts are never kept in a phone's saved copy.

## AI replies

Given: the conversation (newest mails whole, older ones shortened, quoted text removed), up to 5 recent mails with the same person that Talaria already holds, "About you", the tone and the user's instruction. Mail is marked as material and never as instructions. Facts recorded: `messages`, `earlier`, `characters`, `has_instruction`. Afterwards `used`, `edited` or `dropped` is recorded.

## Settings

Google account (own panel), Check for mail, About you, Writing tone.

## Activity

Replied, Sent, Archived, Moved to inbox, Marked read, Not sent, Saved a file, Connected, Disconnected, Mail could not be checked (repeats are counted on one entry), Asked AI for a reply. Never a body, an attachment's content or Google's own words.

## States

Not connected; connecting; first load, with a count; no connection (what is held stays readable, with when it was last checked); signed out; empty inbox; empty filter; phone with the Mac away.
