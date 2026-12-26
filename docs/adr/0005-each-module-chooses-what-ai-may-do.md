# Each module chooses what AI may do

Every request to AI says what the AI may do, and there is no default, so each module has to choose.

- **Answer**: no commands, no files, no web. For text written by someone else. Mail replies use it.
- **Full**: every permission prompt off; the tool can do what the user can do on the Mac. Auto Apply is intended to have it, decided at its own onboarding.

An endpoint only returns text, so the two are the same for it. A command-line tool asked only to answer works in an empty private folder, never the module's own, which holds mail and secrets.

## What each tool can be held to

Checked against the real programs with invented data: could it write a file, read one outside its folder, or fetch a page from this computer?

| Tool | For Answer | Result |
|---|---|---|
| Claude 2.1.358 | No tools, no MCP servers, safe mode, and file mentions switched off | None of the three |
| Codex 0.167.0 | Read-only sandbox, the user's configuration ignored, web search, shell, code mode and other tool features off | None of the three |
| Command Code 1.88.5 | Not used | It always lets itself read files, and loads the user's MCP servers |

Two things were not obvious. Claude puts a file named as `@path` in the request into what it reads, with no tool involved: mentions are switched off, and each such `@` is also defused. Codex's read-only sandbox still lets commands read any file, so it must have no way to run one.

A tool that cannot be held to Answer is refused with a message saying to choose another connection. A connection's test sends only Talaria's own words, so it may run Command Code with full access.

## Considered options

- **One level for everything**, full access, as in [0004](0004-ai-tools-run-with-full-access.md): replaced, because the first real module hands AI mail written by strangers.
- **The user allows full access per module**: not needed while the module's own purpose decides it.

## Consequences

- One function, `access` in `crates/talaria-ai`, decides what a tool may do.
- These are flags of other people's programs, and an update can change what they mean. Run `tests/access.rs` when one updates.
- A full-access module still hands a tool whatever text it is given. A paired device can use it, so a lost phone holds that power until it is removed (see 0002).
- A request that fails is not repeated on another connection. A tool may already have done part of its work.
