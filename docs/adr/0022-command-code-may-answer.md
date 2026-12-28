# Command Code may answer although it can read files

[0005](0005-each-module-chooses-what-ai-may-do.md) refused Command Code for Answer: it always let itself read files. It is now used for Answer, because the user pays for it and no module could use it.

It runs in the empty private folder, without `--yolo`, with `--permission-mode dont-ask --no-skills --no-plugins --safe-mode`, and that folder holds a `.commandcode/settings.json` that denies every tool: `*`, and by name reading, editing, the shell, the web and MCP tools.

Checked on 2026-12-29 with Command Code 1.100.3 and invented data: it wrote no file, fetched no page from this computer and did not read the planted file. Reads were blocked by the denial alone.

## What was given up

What was accepted is reading: a version of Command Code that stops honouring that denial would let it read files of the user's while it answers, with text written by someone else in front of it. Writing a file or fetching a page was not accepted, and `tests/access.rs` still fails on either.

- It still starts the user's MCP servers and lists their tools to the model. Only the denial keeps them from being called.
- Its own flags and settings decide all of this, so an update can change it. Run `tests/access.rs` when it updates.

It is still refused for a request with bounds (filling forms and reading repositories), which only Claude can be held to. AI is chosen per module, so Auto Apply on Command Code reads postings and cannot fill forms.
