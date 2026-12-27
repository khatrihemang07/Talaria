# The session reads the one mail itself

Under 0008 plain code picked the code or link from mails of the site that asks, and the session saw only the code. It failed on real sites: a site's mail comes from another domain than its page, and its link is plain text. So, as the user decided on 27 December 2026, Auto Apply works as the old tool did with a mail connection: the session is listed the newest mails of the last few minutes (sender and subject, at most five), reads the one it picks, types its code, or has Talaria open its link. This replaces that part of 0008. The switch stays off until the user turns it on.

The risk, plainly: a session with full access to the Mac (0007) sees senders and subjects of up to five recent mails, which may include private ones or codes of other accounts, and reads any one of them in full. Strangers write mails, and one could tell it what to do. The instruction to treat mail as data is no hard barrier. What limits it: only mails received since five minutes before the last click, one read at a time but as many as it asks for, each read recorded in Activity, a link opened only if it stands in a mail that was read, and codes with a digit and opened links kept out of steps, pages, errors and answers.

## Considered options

- **Keep the picker and widen it**: rejected. Every new sender or wording needs new rules, and a wrong or missed pick stops the job.
- **AI without tools reads the mail and gives back the code or link**: not taken. A hostile mail would reach no tools, but it is a second AI request and contract for each code, and the user chose the old way.
- **Only mails from the site's own domain**: rejected. Job systems write from domains of their own.
