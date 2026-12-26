# Auto Apply

Applies to jobs from links the user adds: opens the posting, fills the form and sends it. It does not find jobs, track replies, or write resumes or cover letters.

## Decisions

| Question | Answer |
|---|---|
| Needs | Nothing to be turned on. Before the first job: a profile, a resume, ego-browser and a Claude connection. What is missing is said in the list |
| States | Queued, Running, Applied, Stopped. A stopped job says why, and waits for the user or is over |
| Sends by itself | Yes. A job can be added to be reviewed first |
| Runs | One job at a time, whenever something is queued and nothing is paused. A stopped job never holds up the others |
| AI | `read` (`AiAccess::Answer`) reads a posting. `apply` (`AiAccess::Full`) fills a form, with commands naming the secrets blocked. See ADR 0007 |
| Holds | Profile, limits, resumes, sign-ins, and for every job for good: description, answers and what they rest on, page text, one WebP picture per page |
| Secrets | `logins.json`, owner-only, in the module's folder. Talaria types passwords; the agent never needs them and is never shown one |
| From Mail | Sign-up codes and links, only once "Get sign-up codes from Mail" is on. See below |
| Leaves the Mac | What the forms ask for, to the site; the profile, resume text and pages, to the AI connection |
| Waiting items | One for all open questions together, and one for each job that waits for something else |
| Home | Jobs applied to this week |
| Tells the user | Home, and one notification on the Mac when nothing more can run and something waits |
| Removing its data | Deletes everything above, profile and sign-ins included |

## One job

1. **Added.** Links are found in any text. A posting already here is refused, saying which job it is. More than three waiting jobs at one company stop with `pick`.
2. **Read.** Talaria opens the posting and AI without tools notes title, company, place, years, graduation years and whether it is closed. A sentence it quotes must be on the page, or the rule is ignored. Code compares them with the limits. A clear miss stops the job as `not_eligible` with the sentence; Apply anyway goes on.
3. **Filled.** One Claude session uses only `talaria-apply` (below).
4. **Sent, or stopped.**

### The desk

`Desk` (`reach.rs`) keeps every rule, whoever does the work:

- An open required question blocks every click, not only the last.
- A last click is refused when no question was answered, when the user wants to review, and when an earlier last click of this job may have gone through. A button that reads Submit, Send application and the like is a last click whatever the agent says; Apply is one once the page has answers.
- `Applied` needs words on the last page that confirm it. `Unclear` that does hold them is turned back.
- `Stuck` is refused until the agent has read the page again, looked at a picture and tried another way. Then, if nothing was sent, one fresh attempt starts from the posting and is told what failed. Only then does the job stop.
- After a crash: before a last click the job is queued once more; after one it stops as `unclear`. It is never sent twice.

### Answers

| Rests on | Given? |
|---|---|
| Stated in the profile, or worked out from it | Always |
| Supported by the resume, or a sensible default | Yes, listed with the reason. Not for pay, identity numbers, health, work permits or legal history: those are asked |
| Nothing | Asked once, for all jobs that wait for the same thing |

Where several options may be chosen, they are written one per line.

Required boxes are ticked and listed. Optional marketing is left. Long answers use only the profile, resume and posting; a number, employer or school that is in none of them is refused. A new answer goes to the profile, to the company when the question names it, or to this job when it is about one posting only. It replaces the fact with the same meaning.

### The command

The session gets a folder with the resume, the instructions and one program, `talaria-apply`, which speaks to Talaria over an owner-only socket with a token good for that session. `page [--picture]`, `do` (fill, type, select, check, upload and the other steps that send nothing), `next`, `submit`, `sign-in`, `sign-up`, `code`, `done`, `stop`. Everything it prints is text from the page or the desk; never a password.

New accounts use the default password, lengthened by code when a site asks for more: its first three characters are put in again before the `@`. If that is refused too, the job asks.

Pages of the latest five stopped jobs stay open. Older ones are closed and filled again from the saved answers.

## Codes and links by mail

With "Get sign-up codes from Mail" on (off at first), Mail hands Auto Apply the newest mails of the site that asks (ADR 0008, `docs/modules/mail.md`). Plain code picks from them (`codes.rs`); no AI reads a mail.

- `code` waits up to 90 seconds, asking every 8, for mail received since the last `next`, `submit` or `sign-up`.
- A code is 4 to 8 digits, or capitals and digits, also with a dash (`G-123456`, `123-456`), near words such as code, verification, one-time, OTP, passcode or PIN. Never a year, a price, a phone, order or postal number, or simply the first number at hand. Two as likely in one mail are none; in two mails, the newer one's.
- A link is one whose words or address say verify, confirm, activate, reset or password, on the site's own registered domain or that of the job system that wrote. A code is taken before a link.
- The session is told the code and types it. A link Talaria opens in the job's page itself, and says only `opened`. Both are kept out of steps, stored pages, errors and answers, as passwords are; a picture of a page that shows one is not kept.
- When Mail cannot be asked (not allowed, off, not connected, offline) the session stops the job for `code`, and its line says what to do, such as "Allow Auto Apply to get codes from Mail, or enter it yourself". No other interruption.
- A forgotten password can now be reset: `sign-up -` types the usual password into the new-password boxes, as it does for a new account.

## Import

Brings a profile from elsewhere. What it would bring is shown first, without passwords. Nothing uses it until it is accepted; accepting replaces the profile, and dropping it leaves everything as it was.

Saving a fact under a conflict's name settles it, and under a gap's name fills it. A gap that is not filled blocks nothing.

```json
{
  "facts": [{ "name": "Notice period", "value": "30 days", "group": "Work", "company": null, "wordings": [] }],
  "gaps": ["Marital status"],
  "conflicts": [{ "name": "Experience", "values": ["1", "1.5"] }],
  "limits": { "maxYears": 3, "places": ["India"], "remote": true, "graduationYear": 2025 },
  "signUp": { "email": "sam@example.com", "password": "..." },
  "logins": [{ "site": "jobs.example.com", "company": null, "username": "sam@example.com", "password": "...", "google": false }]
}
```

## Activity

| When | Title | Detail |
|---|---|---|
| Added | Added | How many jobs, or the title and company |
| Sent by itself | Applied | Title at company |
| Stopped | Stopped | Title at company, and why in a few words |
| The user's own changes | Answered, Marked applied, Not applying, Removed, Profile changed | Never an answer |

Undo takes back `remove`, `not_applying`, `mark_applied` and profile changes, also after a restart. What was sent cannot be taken back.
