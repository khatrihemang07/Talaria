# A module offers, and the user allows

A module can get something from another without knowing its code. The giver names what it offers in its manifest, the asker names what it takes and which of its own switches allows it, and the engine carries the question and the answer. The switch is off until the user turns it on. The first pair: Mail hands the newest mails of a job site to Auto Apply, which picks the sign-up code or link out of them.

ADR 0009 replaces what is said here of which mails are handed over and who reads them: the Auto Apply session now reads the one mail itself, whoever sent it. How an offer works stays as it is here.

An offer is no API method, so a paired device cannot ask for one; turning the switch on is an ordinary setting, which it can. A module asks with a callback, as it asks AI: the giver is called under its lock only to set the work up, the work runs with no lock held, and an answer that takes too long is given up. What is handed over is recorded as it is handed over, or not handed over.

## Considered options

- **One module depending on the other**: rejected. Modules never import each other, and either can be off.
- **The giver publishing events everyone may read**: rejected. Mail is private; it goes to one asker, when it asks, because the user said so.
- **A page of the shell's that lists all links**: not needed for one. The switch sits in the asker's settings, where the user looks for what it does.
- **The session reading the mail itself**: rejected. It has full access to the Mac (0007), and a mail is written by strangers.

## Consequences

- The question and the answer are JSON, agreed between two modules and checked by no compiler. Each side has tests of what it sends and reads.
- Mail decides who may be written to about: a mail is handed over only when Gmail says it is from the site or from a known job system, and arrived after the asking. It reads no code itself.
- The session is told a code, and nothing else of a mail. A link is opened by Talaria, and only to the site itself or to the job system that sent it.
- The site is the page that asks. A hostile page can lead the session to another site and ask there, so a code for any site whose "forgot password" the session can reach is within reach of a misled session. Sites where anyone can have a page, such as Google's, get nothing. Codes guard accounts: the switch is the user's to decide.
