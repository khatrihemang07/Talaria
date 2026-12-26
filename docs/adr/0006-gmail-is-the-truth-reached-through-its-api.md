# Gmail is the truth, reached through its API

Mail holds a copy of the last 30 days and nothing that Gmail does not also hold, apart from what is still on its way out. Whatever the user does is shown at once, kept in an outbox and made in Gmail afterwards. Where the two differ, Gmail wins: a change it refuses is undone here by reading the conversation again, and a damaged or emptied copy is simply loaded once more. Each user brings their own Google project.

## Considered options

- **IMAP and SMTP with an app password**: rejected. Simpler to set up, but the password reaches the whole account, including deleting for ever, and threads, labels and history have to be rebuilt by guesswork.
- **The mail held here as the truth, synced both ways**: rejected. Talaria is not where this mail lives; merging two masters is work with no one asking for it.
- **A Google project of Talaria's own**: rejected. An app for `gmail.modify` must pass Google's review, and the repository is public.
- **Sending with `messages.send`**: rejected. A lost answer cannot be told from a mail that never left, and searching for our `Message-ID` lags and may miss it. A draft is deleted by Gmail as it sends it, which answers the question.

## Consequences

- Setting up takes a few minutes in Google Cloud Console.
- Without the network, held mail can be read and changes wait; nothing is searched or loaded beyond what is held.
- The token is never revoked from here: permission is per user and project, and other tools of the user's may share it.
- A change made in Gmail while ours waits is overwritten by ours when it goes.
