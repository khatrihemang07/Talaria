# Mail hands over statement files, from senders the user approved

Transactions can get statements that arrived by mail. Mail finds mails that look like statements, the user approves their senders once, and from then on Mail hands over the files attached to such mails, and nothing else of them. The link is off until the user turns it on (ADR 0008). Mail reads Gmail for it directly, because it holds only the last 30 days and statements go back years.

A mail is written by strangers and anyone can claim to be a bank. So a file is handed over only from an address the user approved, compared whole, in a mail Google says really came from that address's domain. What is read out of it still passes every check a file added by hand does.

## Considered options

- **Any mail that looks like a statement**: rejected. A stranger's file would be counted.
- **Transactions signing in to Gmail itself**: rejected. One module holds the mailbox and its rules.
- **Handing over the mail's words as well**: rejected. They are not needed, and some banks write how the password is made up there.
- **Bank alert mails for each payment**: put off. Every bank words them its own way, and each would have to be matched with its statement later.

## Consequences

- A bill that comes as a link and no file cannot be fetched. The sender's line says so.
- The first look goes through many mails, so it keeps to Mail's pace and may take a few minutes.
- Mail says when a statement may have come (ADR 0014), so it is counted within minutes. Every six hours Transactions still looks by itself, for what only sorting put with the statements or what was missed.
- A sender a bank changes has to be approved again. Transactions finds the new address by itself, in the latest mail, and lists it as New (0.14.2).
