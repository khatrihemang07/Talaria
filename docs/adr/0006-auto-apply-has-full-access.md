# Auto Apply's form-filling session has full access

Filling a form means driving the user's own browser, and the tool that does it runs from the command line with a script that can read files. A session that can apply can therefore do what the user can do on the Mac. The user chose this at onboarding, as in the tool it replaces.

A hostile page could mislead that one session. What is kept from it: reading a posting is a separate request with no tools; the rules on answering, clicking and sending live in Talaria and not in the instructions; passwords are typed by Talaria and commands that name the file are blocked; mail is never handed over, only a code.

## Considered options

- **Only the browser and Talaria's commands**: not enforceable while the browser tool's own scripts can read files.
- **Passwords in the macOS Keychain**: offered, and declined by the user for now.

## Consequences

- Blocked commands stop mistakes, not a determined attacker.
- Only a tool that can enforce the blocked commands may be used: Claude, for now.
