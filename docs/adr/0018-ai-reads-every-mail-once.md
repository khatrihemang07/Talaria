# AI reads every mail once, after the user says so

To sort and summarise, Mail gives each conversation to the user's AI connection once, by itself, also what banks and shops write. Until now AI saw a mail only when the user asked for a reply.

It starts only when the user presses Read my mail, on a screen that says what is sent, to which model, and what never is. A switch ends it at any time.

## What limits it

- `AiAccess::Answer`: no tools ([0005](0005-each-module-chooses-what-ai-may-do.md)). An answer can only name one of the user's folders and fill in a form. It cannot send, archive, delete or answer.
- Codes, one-time passwords, sign-in and reset links are recognised on the Mac before anything is sent. In doubt a mail is held back. Web addresses are taken out of every mail. Senders the user names are never sent.
- An amount, date, number or quotation the mail does not hold is dropped.
- The model is a small one, chosen for each connection, because the work is large and simple. It was tested on 150 of the user's conversations against a larger one before it was chosen.

## Considered options

- **Rules alone**: kept for fixed formats and for whoever wants no AI, but they leave too much unsorted.
- **Only sender, subject and first line**: rejected. It sorts, but the user wants not to have to read the mail.
- **Only when a mail is opened**: rejected. The list could not say what a mail wants.

## Consequences

- The AI connection sees most of the user's mail. This is said where it is turned on.
- A mail may try to steer its own summary or folder. It can mislead about itself and nothing else.
- Auto Apply does not read these mails again: it asks Mail for what was read.
