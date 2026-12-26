# AI tools run with full access, for now

Replaced by [0005](0005-each-module-chooses-what-ai-may-do.md).

A module asks AI through one shared connection: an endpoint, which only returns text, or a command-line tool on the Mac (Claude, Codex or Command Code). The tools always run with every permission prompt switched off, whichever module asks. They can run any command as the user.

This is a deliberate starting point, not a settled answer. The user wants modules to be able to give a tool real work, and does not yet know which kind of limit will fit. It will be looked at again when a real module needs it.

## The risk

A tool cannot tell the text it was asked about from instructions. A hostile mail or job posting could steer it into running commands, reading files or sending them away. In the Sandbox the mail is invented, so the risk begins with the first module that hands a tool text written by someone else. That module's onboarding must decide this first.

## Considered options

- **Two kinds of request**, answers with tools off and work with full access, the second allowed per module by the user: recommended, and put off by the user.
- **Each module's code decides**: put off for the same reason.

## Consequences

- One function, `access` in `crates/talaria-ai`, decides what a tool may do. A limit is added there and nowhere else.
- The AI page says that these tools can run commands on the Mac.
- A paired device can add connections and ask modules to use them, so a lost phone holds this power until it is removed (see 0002).
- A request that fails is not repeated on another connection. A tool may already have done part of its work.
