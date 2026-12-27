# Mail keeps a record Gmail does not have

Mail keeps its own record beside each conversation: its folder, headline, summary, facts, what it wants, and what the user said about it. It is kept in a file of its own (`record.db`), outlives the 30 days a mail is held, and stays when the Google account is disconnected; removing Mail's data deletes it.

This narrows [0006](0006-gmail-is-the-truth-reached-through-its-api.md): Gmail stays the truth for mail, and what can be loaded again still is. The record cannot be loaded again.

## Considered options

- **Folders as Gmail labels**: rejected for now. They would show on every device, but fill the account with labels, cost calls for each mail, and hold neither summaries nor the user's words.
- **Fixed kinds**, as the user's earlier app had: rejected. They cannot follow the user, who found changing them a headache.
- **Several labels or tags to a mail**: rejected. The same mail in two places raised the question of what archiving it in one of them means.
- **Tables in `mail.db`**: rejected. A file of another version is set aside there and loaded again, which would lose the user's words, and mail still waiting to be sent with them.

## Consequences

- `record.db` is migrated, never set aside for its version. A newer one is refused, not renamed.
- What a mail says decides its folder, never its sender. A correction holds for the sort of mail: this sender and this shape of subject.
- The words of summaries and of the user never reach Activity, the AI record or an error.
- Leaving Talaria leaves the record behind.
