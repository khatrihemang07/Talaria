# Auto Apply

Applies to jobs from links the user adds: opens the posting, fills the form and sends it. It does not find jobs, or write resumes or cover letters. With the user's leave it follows what companies answer by mail ("Replies in Mail"). A resume is one the user added, or one Resume makes.

## Decisions

| Question | Answer |
|---|---|
| Needs | Nothing to be turned on. Before the first job: a profile, a resume (added, or Resume's), ego-browser and a Claude connection. What is missing is said in the list |
| States | Ready, Queued, Running, Applied, Stopped. A ready job waits to be started. A stopped job says why, and waits for the user or is over |
| Sends by itself | Yes. A job can be added to be reviewed first |
| Runs | One job at a time, in the order the user gave, whenever something is queued and nothing is paused. A stopped job never holds up the others |
| AI | `read` (`AiAccess::Answer`) reads a posting. `apply` (`AiAccess::Full`) fills a form, with commands naming the secrets blocked. See ADR 0007. `message` (`AiAccess::Answer`) reads what the user writes |
| Holds | Profile, limits, resumes, sign-ins, and for every job for good: the posting as read (sections, facts, things to watch for, fit, its own words), every attempt with what it did, said, took and cost, answers and what they rest on, page text, up to two WebP pictures per page (on arrival, and after it was filled) |
| Secrets | `logins.json`, owner-only, in the module's folder. Talaria types passwords; the agent never needs them and is never shown one |
| From Mail | Sender and subject of up to five recent mails, and the one the session reads, only once "Get sign-up codes from Mail" is on. See below |
| Replies | What Mail recorded of mails about these jobs, only once "Follow replies in Mail" is on. See below |
| From Resume | A PDF for a job, its text and its stretched skills, only once "Use resumes from Resume" is on. Resume is given the job's company, title and posting. See below |
| Leaves the Mac | What the forms ask for, to the site; the profile, resume text and pages, to the AI connection. Reading a posting sends the profile's lines without name, contact, birth date, pay and other sensitive ones, and the text of the resume the job would go with, which the form-filling session is sent too |
| Waiting items | One for all open questions together, and one for each job that waits for something else |
| Home | Jobs applied to this week |
| Tells the user | Home, and one notification on the Mac when nothing more can run and something waits |
| Removing its data | Deletes everything above, profile and sign-ins included |

## One job

1. **Added.** Links are found in any text, and added to start at once or to wait in Ready. Nothing is read then: only the very same address counts as already here. A posting already here is refused, saying which job it is. More than three waiting jobs at one company stop with `pick`; a job the user approved, answered or retried, or that has had an attempt, is left out of that. Two links that differ only by a route in the fragment (`#/`, `#!`) are two postings.
2. **Read.** Talaria opens the posting. Where that is only LinkedIn's notice that a link leaves LinkedIn (on linkedin.com or lnkd.in, in the notice's own words), it opens the one outside link the notice names before anything is read, at most two notices in a row, and that page's address becomes the job's; the session is taken past the same notice. It opens what the main part folds away ("see more"; never anything that applies, signs in or leads elsewhere), and takes the page without menus, lists of links and other jobs, with the page's `JobPosting` data when it has some. AI without tools notes whether the page describes the job (says what it does or requires: a form's fields, a title or a notice do not count, and a description of 30 words or more in the page's data always does), title, company, place, its country (only when the text or a well-known city says it), years, graduation years and whether it is closed, the posting in sections, its facts (pay, place, dates and the like), what to watch for and how the profile meets what it asks. A sentence it quotes must be on the page, or the rule, fact or warning is dropped; a fact the page's data states needs none. The fit is judged from the profile and the resume: a stretched skill is met in part at most, and "missing" only means neither says so. Code compares them with the limits. A place rules a job out only when its country is known and neither the city nor the country is wanted, and never a remote job when remote is wanted. A clear miss stops the job as `not_eligible` with the sentence; Apply anyway goes on.
3. **Filled.** A job that passes the limits gets its resume (below), and then one Claude session uses only `talaria-apply`.
4. **Sent, or stopped.**

### The same application twice

Every page an attempt gets to is kept for the job when its address can say which posting it is: a sign-in page, a short link or a page every job there shares never does. A job is compared, on its link and on every such address, with each other job that was sent, may have been (a last click was made) or waits for review: the same address and role, or the same company and job number. This runs on every page it gets to and once more before every last click, and stops the job naming the other one. "Apply anyway" still sends it, saying it may be the second application.

Undo gives no approval back, and a change of options is not undone once an attempt has begun since.

### The company's own page

When an attempt first gets from another site to the employer's page (no job board, form service or Google):

- A page of 80 words or more is read the same way, once, beside the session, which does not wait for it. When it is about this job and describes it, it leads: its sections and words, its facts first, and where it differs from what was read first is said in plain words. The first version is kept. The session is given the version it started with. Folded parts are opened as the page is got to, never on one the session is already at work on.
- It decides the limits too, by the same checks and quoted sentence: a job that breaks one stops as `not_eligible` before it is sent, unless the user said to apply anyway. A last click waits for this reading, also when the attempt that asked for it is over. It counts as asked only once it was kept or AI failed at it; one let go by stopping the job is asked for again.
- One that describes no job, such as the application form, replaces and decides nothing: the description, sections and facts read first stay.
- The company's name and number follow that reading either way, but never over a name the user set.

Jobs of earlier versions have their stored text read into sections once, one at a time, when nothing runs; no page is opened. A job that fails twice is left as it is.

### The record

Every action is written down in words made from the page's labels: what was filled, chosen, ticked, uploaded and pressed, signing in, mails, and each new site. What was put in goes with it, but never for a password or code box, never a value from a mail, and nothing on a sign-in page. Each page is pictured when the session gets to it and after it was filled; what shows of it is pictured after every action for the live view. A picture of the visible part is about 5 to 25 KB and one of a whole filled page 10 to 40 KB on the practice pages, so a job of five pages stays well under 1 MB.

The session is asked to say in one sentence what it is about to do. Talaria keeps the first sentence of what it writes, at most 160 characters, without passwords, mail codes or runs of words from a mail, and drops a repeat. No rule takes it as fact. Neither Activity nor the record of AI requests holds any of it.

Time in an attempt is counted by a clock that only goes forward.

### Closed, or no way to apply

`closed` stands only when a page of the attempt, or the posting as read, says so in words `guard.rs` knows; the job's line quotes that sentence. A claim nothing says is turned back once, and claimed again is kept as `no_way` ("No way to apply"): the posting gives no way to apply that holds this job, such as an Apply that leads to a site without it. The session can also say so itself (`stop no_way`), once it has looked at a picture. Its line is the session's reason, else "No way to apply was found on" the site. It is over, can be tried again, and reads the posting anew then.

### Steering

- **Start** queues the ready jobs named, or with none named every ready one the user did not stop. It does not end a pause.
- **Stop** ends one job's turn and the next starts. The job returns to Ready, marked as stopped by the user, and only naming it starts it again. One in the queue that never ran is only moved back. No notification is sent for a job the user stopped. If a last click may have been made it stops as `unclear` instead. The click and the stop are decided under one lock, so neither slips past the other. Pausing is separate: it stops the queue, not the form being filled.
- Ready and queued jobs can be **moved** among their own, and their review, resume and tailoring **changed**. Changing what an approval was given for drops the approval.
- The **company** the user names is never read over.

### The list

Jobs stand in five stages: Ready, Queued (the running one too), Needs you, Applied and Over. The engine searches, filters by column and day, sorts, groups by stage or date, counts the week from Monday (a day's count is what choosing it shows) and pages by 50. Column choices are keys the interface words: a stop or state, `under_1`, `1_to_3`, `over_3` for time taken, `under_10`, `10_to_30`, `over_30` for AI cost, `4/6` for fit.

A row says the specific thing: the question itself (with more than one, their number first), who a mailed code went to, the sentence that ruled it out or closed it, the confirmation, where it got stuck, its place in line with an estimate from the median attempt.

What a list needs is kept on each job and worked out again in the same transaction as every event written, so listing reads no events. A job's page is read from them: each attempt, how it ended, and its pages with what was done and answered on each.

While a job runs, `live` gives the agent's latest sentence, what it has done, its page and a picture, and says whether there is a picture of the resume made for it. What is told of an action never holds a saved password, and a picture that shows a secret is dropped.

It also gives what the attempt has cost so far: what is written down, and the session's running estimate (`docs/architecture.md`, AI). A session writes one cost, when its work is over and however it ended: Claude's bill, else the last estimate, else none. Resume writes what each of its requests cost as it goes, so the attempt's cost and the job's "AI cost" hold the resume too.

Each cost is written with what it was for: reading the posting, the resume, or filling the form. The job's page shows the split, with what second and later attempts took. Costs written by earlier versions say nothing of what for and are shown as not split. The `costs` query gives Settings, AI, Usage what sent and unsent applications came to: one belongs to the month it was sent, or else last changed, with all it ever cost, and removed jobs count too.

And it says what is waited for and for how long since the last thing shown (a doing, words or a new page): `page` while a browser command runs, `mail` while `mail` waits, `reading` while the posting is read, `resume` while Resume makes one, else `thinking`. None of this is written down.

### The desk

`Desk` (`reach.rs`) keeps every rule, whoever does the work:

- What is answered on a sign-in page is no answer of the application: it makes no later Apply or Finish a last click, and counts for no last click or confirmation. A sign-in page has a password box, or a button or link to sign in with Google ("Apply with Google" is not one). It counts as a form all the same when it takes a file, has more than four boxes (two with Google alone), has a button that finishes, sends or begins with Apply (a bare Submit beside a password box may only sign in), or is where the session says `submit` with answers: a last click too many is better than one missed.
- An open required question blocks every click, not only the last. Proposed again as optional, or answered, it is open no longer.
- A value that was not accepted, or one other than the user's own answer, blocks every click until it is put right or cleared.
- A last click is refused when no question was answered, when the user wants to review, and when an earlier last click of this job may have gone through. A button whose name begins with Submit or Send is a last click whatever the agent says, unless it is about a code, OTP, link, email or verification. Apply is one once this attempt has an answer; Finish, Confirm, Complete, Done and Place application once the job has one. `do` clicks nothing with such a name, or one that moves on.
- A confirmation counts only when its sentence is new: on the last page seen, and on no page written down up to the last click. With no last click, up to the last page that got answers, and there must be answers. `Applied` needs such words; `Unclear` is turned back when there are some.
- A last click the browser did not make (the button was disabled or gone) is written down as not sent. One the page shows sent nothing is taken back only with quoted words, no new confirmation, and either an error worded near them or a page that still has fields to fill and a button that goes on, or a form's last step: a button that sends beside one that goes back into it.
- A confirmation new since the last click counts from any page written down after it, not only the last: the job is `applied` whatever the session then says or whatever stops it, and the session is told at once that what the site still asks, such as verifying an address, is optional. "You have already applied" on this posting's own page, new since this attempt's click, says it too.
- Once a last click counts, every stop the agent or a fault states ends as `unclear`, except `applied`, and `already_applied` and `closed` when the page says so. Questions and review first need the click taken back.
- An approved job sends what the user saw. A changed or new answer is not sent: the approval is dropped and the job waits to be looked at again. The same value written another way is not a change.
- "Not applying" and a message do not forget a last click. Only "It went through", Try again, which says it may be sent twice, or plain words for a second application go on.
- `Stuck` is refused until the agent has read the page again, looked at a picture and tried another way. Then, if nothing was sent, one fresh attempt starts from the posting and is told what failed. Only then does the job stop.
- After a crash: before a last click the job is queued once more; after one it stops as `unclear`. It is never sent twice. A ready job stays ready.

### Messages

The user can write to any job that is not removed, in any state (ADR 0013). The message is kept and answered "Sent." at once; Activity says that one was sent and for which job, never the words. At most 2000 characters. Messages are read one at a time, in order, beside the queue.

A request without tools (`message`) is given the message, the six before it, the job's title and company, its state in code's words, the open questions and the intents; never page text, answers, passwords or mail. It returns an intent, the words of the message that show it and, when it cannot tell, one question back. Code then acts from the job as it now stands:

| Meant | Not run or stopped, no last click counts | Running | A last click counts, or applied |
|---|---|---|---|
| Do or know this | Kept for the job, which starts anew, first in the queue | Given to the session with its next reply | Kept; nothing runs. Asks about a second application when it may have gone through or a twin was sent; on a sent job says it is kept as a note, and asks nothing |
| Send it as it is | Up for review: sent, as with Send. Else as above | As above | As above |
| It is sent | Marked applied, on the user's word | Stopped, then the same | The same; said, when already applied |
| Apply again | As the first row | As the first row | A second application, see below |
| Not applying | As the action | Stopped, then the action | "It cannot be taken back" |
| Stop | Queued: back to Ready. Else "It is not running" | As Stop | As Stop |
| Review first, general resume | As a change; a stopped job keeps it for its next try | Review first holds for this attempt's last click; the resume from the next try | Said that it has been sent |
| A question | Answered from the job's record, by a second request without tools, at most 400 characters. It can do nothing | The same | The same |
| Unclear | The question back | The same | The same |

The general resume is the profile's usual one, or with none added the one Resume gives, untailored. A job that a limit ruled out passes it only when the words plainly say to apply anyway; a twin never. A job whose posting was sent under another job, or that the site says was applied to, asks about a second application. Only a job that now reads Applied keeps a fact as a note.

**A message never overrides a later act.** It is kept with how the job stood. When the user has acted on the job since, or it stopped, was sent or came up for review, whatever queues, sends, approves, applies again or uses another resume does nothing and says the job has changed; stopping, not applying and looking first still hold. "Send it" counts only for a form that was up for review as it was written. The agent's question ends with the same, and with what a mail settles.

**A second application** needs plain words: the quoted words stand in the message, are two or more, speak of applying or sending and say "again" in some way ("try again" does not), and the message is no question and holds no negation, condition, time or doubt ("after", "later", "maybe", "instead" and the like); a no that speaks of it gets "Left as it is"; or the agent's question was the message before, nothing was tried since, and the message is plainly yes. A quote about sending something else, such as a code, a link, a mail or a file, asks too. One such word allows one application: after its last click it counts no more. It also ends with every act of the user on the job but moving it in line and correcting the company's name; Start, Try again and Send are the user's own word for the attempt they start. So do the agent's question and what an earlier message asked for. A message that speaks of applying or sending and says no takes a second application back while it waits, runs or has stopped. Undo never brings one back, and an Undo is refused once the job has been acted on or settled since. Answers and saved facts queue no job whose second application stopped. A note to a second application that has stopped asks again before anything is sent; Send and the job's options work as usual. A click the page shows sent nothing leaves the first one counting. A job that was sent keeps its mails, their states and suggestions meanwhile; a later mail is only suggested. Taking back a second application gives the job back as it stood before it was asked for: stopping it or not applying before its click, also because a message could not be read, leaves an applied job applied with its first confirmation ("Stopped. It stands as sent on Sat 26 Dec.") and an unclear one unclear, its first click counting. One that ends by itself without a click waits as any job does, and starting it, trying it again or sending it says it is a second application. Start all never takes a job that was sent. Nothing of the first application confirms the second. `applied` keeps the first time until a new one replaces it, and the line says "Sent before".

**A running session** gets the words once, at the head of its next command's reply, and may answer once with `reply`, scrubbed as its sentences are, at most 300 characters. No last click is made while words wait. A link in them opens with `open-link`. Words a session never got are said to the job as it stands when the attempt ends; after the user's own Stop they only wait for the next try.

**Nothing is sent over a message that is not read.** No last click is made while one of the job's messages waits or is read, and the queue passes such a job by. A message not yet read when Talaria closes is read after it starts, before its job may run; one of a removed job waits, and is read when Undo brings the job back. When a message cannot be read, a job that is running or in line is stopped, unless a last click counts, and says so; any other is told why and nothing is done.

### When something else fails

When the browser, AI, the network or a usage limit fails, the job goes back into the queue and the queue waits, saying why. It tries again after 1 minute, then 5, then every 15, and at once on Resume or when a job is added. A fault that lasts is told once. A fault of one page is that job's own: one fresh attempt, then `trouble`.

### Answers

| Rests on | Given? |
|---|---|
| Stated in the profile, or worked out from it | Always |
| Supported by the resume, or a sensible default | Yes, listed with the reason. Not for pay, identity numbers, health, work permits or legal history: those are asked |
| Nothing | Asked once, for all jobs that wait for the same thing |

Where several options may be chosen, they are written one per line.

An answer that declines ("prefer not to say", "decline to self-identify") is always accepted. A country a question names is part of its meaning, so a work permit question about one never shares an answer with another. "PAN India" is not an identity number, and only the user's own health is sensitive.

Required boxes are ticked and listed. Optional marketing is left. Long answers use only the profile, resume and posting; a number, employer or school that is in none of them is refused. A new answer goes to the profile, to the company when the question names it, or to this job when it is about one posting only. It replaces the fact with the same meaning.

### The command

The session gets a folder with the resume, the instructions and one program, `talaria-apply`, which speaks to Talaria over an owner-only socket with a token good for that session. `page [--picture]`, `do` (fill, type, select, check, upload and the other steps that send nothing), `next`, `submit`, `sign-in`, `sign-up`, `signed-in google`, `mail`, `mail <id>`, `open-link`, `done`, `stop`. Everything it prints is text from the page, the desk or a mail; never a password. Enter is pressed only in a list, or in a box that says it searches (`enterkeyhint="search"`) and is in no form: elsewhere it may send the form.

### Signing in

In this order: the saved sign-in; Google, if the page offers it; applying without an account, or a new one; a code or link by mail. A sign-in page says in one line what is saved for its site: a password, Google or nothing.

On Google's pages the session picks the user's account and allows name and email. Talaria types no password on a google.com address. If Google asks for a password, phone or passkey, the job stops as `captcha` and waits at the browser. `signed-in google` saves the site whose Google button was clicked, once the page is past Google and past signing in. A password saved for the site stays; the Google sign-in is preferred, being what worked last, and where the page has a Google button `sign-up` points to it instead of making a second account. Without the button the account is made. A sign-in saved for the very host comes before one of a parent domain.

A new tab becomes the page worked on, also one that opened after a command had ended. The one that opened it stays, since a sign-in window reports back to it; other tabs the job opened are closed. A tab the user opened is never closed, followed or worked on. When the page closes, work goes on with its opener, or else the newest tab of the job, or else a new one. A command meant for another page than the one now in front does nothing and prints the new page, since its refs may name other things there.

New accounts use the default password, lengthened by code when a site asks for more: its first three characters are put in again before the `@`, as often as it takes. If that is refused too, the job asks.

A password is typed only on an https page (this Mac's own addresses excepted), and the user name never into a password box.

Pages of the latest five stopped jobs stay open. Older ones are closed and filled again from the saved answers.

A resume is deleted when removed, unless an application was sent with it. A paired device can send one of 750 KB at most; a larger one is added on the Mac.

`apply.db` is at version 3, which an earlier Talaria does not open. On the way there, a job stopped as closed after a session was at its pages, where no page, not the posting and not its line say it is closed, becomes `no_way`.

Only a damaged `apply.db` is set aside, under a name of its own. A newer version, or a passing error, keeps the module from starting and says why.

## Resumes from Resume

With "Use resumes from Resume" on (off at first), Auto Apply asks Resume for each job (ADR 0008; the exchange is in `docs/modules/resume.md`, "For Auto Apply"). Adding links then offers "Tailor the resume", off at first.

- A resume the user chose for the job is sent as it is, and Resume is not asked.
- With no description read, Resume is asked without tailoring, and where tailoring was wanted the job says "Not tailored. The page has no job description." A company page that later describes the job turns tailoring on again, for a job that has no resume yet or one the user starts or tries again.
- It is asked once the posting is read and passes the limits, before the form. The job shows "Making the resume" and waits up to ten minutes. Removing the job, turning the module or the link off, or pausing ends the wait at once; a pause puts the job back in the queue.
- The PDF is kept in the module's folder (`made/`, owner-only) with the job for good, and its text is what the session gets. Every later attempt, and an approved one, sends the same file, but for a general one that went because tailoring failed: when the user starts or tries the job again, tailoring is tried again, unless that form was approved or the job was sent. After a crash before it was kept, Resume is asked again for the same job and hands over the same page.
- While it is made, each step Resume tells ("21 lines written") is written as something the job did, so it shows in the live view and on the job's attempt as it happens. A step of an attempt that is over is let go. What Resume spends is written on the job however the wait ended: stopped, paused, or failed after spending (ADR 0020).
- The job view says "Tailored for this job" or the general one's name, and why it is not tailored when that was wanted. "Open the resume" opens the file on the Mac.
- Resume also hands over the finished page as SVG, kept beside the PDF (`resume_drawing`). The live view shows it until the form's page has a picture, and then on a press of "Resume"; the job's page shows it under "Resume", enlarged by pressing. It is shown as an image, never put into the page as markup. One over 2 MiB, or that is no SVG, is not kept.
- When Resume cannot answer (off, not ready, an error, too long), an added resume goes instead and the job says why. With none added, the job stops as `trouble` and says so. An added resume is not asked for while Resume could give one.
- What was approved with an added resume is sent with that one; Resume is not asked then.

**Stretched skills** are skills the resume lists that the user has not used (ADR 0011). The session is told which, and the desk holds it to that. Where a question or an answer names one (whole names: Java is not JavaScript, C is not C++), an answer that states years, past use or level is kept only when the profile, or what the user said about the job, states it. Otherwise it is asked once, like any other question. A long answer may speak of the skill but not say it was used. "Are you willing to work with it?" may be answered yes, and it may stand in a plain list of skills.

## Codes and links by mail

With "Get sign-up codes from Mail" on (off at first), Mail hands Auto Apply what the session asks for (ADR 0009, `docs/modules/mail.md`). The session reads the mail itself; no code picks anything out of it.

- `mail` lists up to five mails, newest first, with sender, subject and age, from five minutes before the last click that may have had the site send one. With none there yet, it looks again after 20 seconds.
- `mail <id>` prints that mail's sender, subject, words (cut at 4000 characters) and first 30 links, headed as data from strangers.
- `open-link` opens a web link in the job's page only when it stands in a mail read in this attempt, as a link or written out, and leads to a public address: not this Mac, a home network name or a bare IP address. Where the link then redirects is not checked.
- A mail goes only into the reply. Kept out of steps, stored pages, errors and answers as passwords are: a value typed that is a word of a mail read, four characters or more with a digit or all in capitals, also one written in groups ("482 913") or typed a box at a time, unless the profile or resume holds it or it is a year from 2020 to 2035; a code (4 to 10 letters or digits, one of them a digit) that is quoted; an opened link, and what it names `code`, `token`, `otp`, `key` or `ticket`. A picture of a page that shows one, or whose boxes spell one, is not kept. That the session repeats nothing else of a mail is an instruction, not something code enforces.
- When Mail cannot be asked (not allowed, off, not connected, offline) the session stops the job for `code`, and its line says what to do, such as "Allow Auto Apply to get codes from Mail, or enter it yourself". No other interruption.
- A forgotten password can be reset: `sign-up -` types the usual password into the new-password boxes, as it does for a new account.

## Replies in Mail

With "Follow replies in Mail" on (off at first, apart from the codes), Auto Apply asks Mail what it recorded of mails about the jobs that were sent or may have been (ADR 0014, `docs/modules/mail.md`). It asks when Mail says there is news and when those jobs change, on a thread of its own with no lock held. Kept of a mail, in `apply.db`: thread, mail id, sender, subject, time, kind, sentence, what it asks and by when. Never the mail.

**Which job** (`placing.rs`). Alone, only when: its number is one job's number at that company; its title is one job's title there and no other's; its conversation is placed already; or it is a confirmation that came within 15 minutes after the only send to that company, naming no other title (another number beside the right title does not count: a career site's address often has one of its own). It must be newer than the send, and the company must be the same one by name (forms such as Ltd, Corp. or "& Company" aside). A conversation places its next mail only when that names no other title or number, and no other job at the company was sent since the last one placed, unless it names this one. A longer form of the name, or anything else at the company, is a **suggestion** with its reason: nothing changes until Yes, "Another job" or "None of these". Nothing is guessed across companies. On a job that was applied to a second time nothing is placed alone at all, since a mail may speak of the first: it is suggested, as "You applied there twice". A suggestion that waits on a job is dropped when that job is sent again.

**States** of an applied job, from its mails: Received, Asks you, Interview, Offer, Rejected. The newest decides, but received never takes back a later one. Asks you and Offer stand under Needs you until Done, or a later mail of the same conversation; a day that has passed still asks, and says so. Rejected stands under Over. The State filter counts an offer under `asks`. A suggestion brings a job to Needs you only when its mail asks something. 30 days without a mail: "No reply", which is no state, and said only while the switch is on and Mail could give, Mail has been asked for all it has since the job was sent, and that answer is under two days old. Not knowing is no "No reply". A second application keeps the mails of the first, and they say nothing of it.

**Did it go through?** A job stopped as `unclear` becomes Applied when a confirmation, request, interview or rejection with a quoted sentence is placed on it alone; the sentence is its confirmation. Never by a suggestion itself. The user's Yes, or naming the job, does the same, for an offer too: it is their word, and a job left open might be sent twice. Undo takes it back, and so does saying the mail is about another job. Only a mail that came after the job's last click settles anything: an older one is kept with the job and says nothing of that send. The job keeps which mail settled it.

Acts, each with Undo: `mail_yes { id }`, `mail_other { id, job | null }`, `mail_done { id }`. A row gains `heard`, `quiet` and `probable`; a job `mails`, `probable`, `asking` and `follows`. Turned off, what was placed stays shown, with its states and suggestions, and nothing new comes.

**Asking.** Mail gives at most 100 mails at a time, newest first. A round asks on, page by page and with no lock held, until there are no more, at most 10 pages. It always begins at the oldest send, with no mark of where it got to: Mail reads older mails later than newer ones. It asks on news, when the sent jobs change, and once a day. A mail's words are a stranger's: shown as text, given to no AI, and the reason for nothing but these states.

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
| Steered | Started, Stopped, Reordered, Changed, Company corrected | Title at company, or how many jobs |
| Written to | Message sent | Title at company, never the words |
| Done on a message | Told what to change, Applying again, Sending, Stopped, Changed, Marked applied, Not applying | Title at company; Undo as for the action |
| Sent by itself | Applied | Title at company |
| Stopped | Stopped | Title at company, and why in a few words |
| The user's own changes | Answered, Marked applied, Not applying, Removed, Profile changed | Never an answer |

Undo takes back `remove`, `not_applying`, `mark_applied`, `reorder`, `change` and profile changes, also after a restart. What was sent cannot be taken back.
