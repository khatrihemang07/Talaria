# Architecture

Read `GLOSSARY.md` and `docs/adr/` first. Rust owns data and rules; the interface renders and calls.

## Crates

| Crate | Holds |
|---|---|
| `crates/talaria-core` | `Engine`, the `Module` contract, settings store, API dispatch. No Tauri. |
| `crates/talaria-sandbox` | Four sample modules and the `serve` dev server. Never in a production build. |
| `src-tauri` | The Mac host: window, menus, Dock, menu bar icon, one `call` command. |

## The contract

A module implements `Module` and is registered in exactly one list. Modules never import each other.

- `manifest()`: id, name, description, prerequisites, setting definitions. Constant.
- `start(ctx)` / `stop()`: called when turned on or off, and at launch and quit. `ctx` gives the module its own data folder, its settings, and a way to say "I changed".
- `home()`: what it offers Home: waiting items, figures, coming up, activity.
- `query(name, input)`: read its own data. `act(name, input)`: change something, returning a message and, where possible, an undo token. `undo(token)`.

`Engine` is the only public entry: it owns the modules, applies prerequisites, stores settings, and merges what modules offer Home. A module that fails or panics is marked failed with a readable reason; the others carry on (so release builds unwind, not abort).

## One API, two transports

`talaria_core::api::dispatch(engine, method, params)` is the whole API. The app reaches it through one Tauri command, `call`. The sandbox dev server reaches it through `POST /call` on 127.0.0.1. TypeScript types are generated from the Rust types; a test fails when they are stale.

## Platforms

The same app is built for macOS and Android. The Mac can be the engine. A phone cannot, so the production Android app is a companion: until connecting to an engine is built, it reports `no_engine`, opens normally, and explains what is missing. Module calls then return `prerequisite`. The Sandbox app runs its sample modules on the device itself on every platform, so the full interface can be used on a phone.

Every error crossing the API is `{ code, message, details? }`. `message` is written for the user.

## Interface

`ui/src/shell` owns the sidebar, header, landscape, modal frame, lists, command menu and toasts. A module folder supplies its list rows and modal content only. `ui/src/lib/client` is the only code that knows which transport is in use.

## Settings

One versioned TOML file in the data folder, a `[core]` table and one table per module. Writes go to a temporary file and are renamed into place. A file that cannot be read is moved aside, defaults are used, and the user is told. Unknown keys are kept.
