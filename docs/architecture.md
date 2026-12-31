# Architecture

Read `GLOSSARY.md` and `docs/adr/` first. Rust owns data and rules; the interface renders and calls.

## Crates

| Crate | Holds |
|---|---|
| `crates/talaria-core` | `Engine`, the `Module` contract, settings store, Activity, API dispatch. No Tauri. |
| `crates/talaria-link` | The companion link: the engine side (`Link`) and the companion side (`Companion`). No Tauri. |
| `crates/talaria-ai` | Reaches AI for the engine: the command-line tools, OpenAI-compatible endpoints and saved API keys. |
| `crates/modules/<id>` | One real module each. Depends on `talaria-core` and nothing else of Talaria's. |
| `crates/talaria-sandbox` | Mail on an invented mailbox, Auto Apply and Resume on invented work, Transactions on invented statements, and the `serve` dev server, which has a `Link` in front of them. Never in a production build. |
| `src-tauri` | The Tauri hosts, Mac and Android: window, menus, Dock, menu bar icon, the commands the interface calls. |

## The contract

A module implements `Module` and is registered in exactly one list. Modules never import each other.

- `manifest()`: id, name, description, prerequisites, setting definitions, contract and whether undo tokens survive a restart. Constant.
- `start(ctx)` / `stop()`: called when turned on or off, and at launch and quit. `ctx` gives the module its own data folder, its settings, a way to say "I changed" and a way to record what it did by itself.
- `home()`: what it offers Home: waiting items, figures, new things, coming up.
- `offer(name, to, input)` and `offer_ready(name)`: what it gives another module (below).
- `query(name, input)`: read its own data. `act(name, input)`: change something, returning a message, how Activity shows it and, where possible, an undo token. `undo(token)`.

`Engine` is the only public entry: it owns the modules, applies prerequisites, stores settings, and merges what modules offer Home. A module that fails or panics is marked failed with a readable reason; the others carry on (so release builds unwind, not abort).

## Launch

Opening the engine (settings, Activity, the AI record) is apart from starting the modules. `Engine::open` or `open_with_ai` returns with every module off; the host then builds the window and the link and calls `start_modules` on a thread of its own. The modules that were on start side by side, each on its own thread, one that takes from another only after that one. Until all have started, whatever needs a module waits: `modules`, `home`, `query`, `act`, `undo`, turning a module on or off, setting a module's setting and removing its data. Settings, `info`, Activity and AI do not. `started` says which it is, for the main thread, which must never wait. A module that fails or panics while starting is marked failed. Quitting meanwhile leaves what has not started off. `Engine::new` and `with_ai` do both at once, for tests and the dev server.

## Saying what changed

`Engine::on_change` tells the host `Touched::Module(id)` when only that module's data changed, and `Touched::Everything` for settings, AI, devices, modules on or off and data removed. Home, the list of modules and Activity may change with either. A module says only that itself changed; where the engine carries something between two modules (an offer, or news of one) it says so of both.

The host puts a burst together (`Changes`), gives it to `Link::changed` for companions (`docs/companion-link.md`) and to the interface as the event `engine-changed`, `{ "modules": ["mail"] }` or `{ "modules": null }` for everything. `device-changed` always means everything. While the Mac's window is closed or minimised the event is held back (`src-tauri/src/held.rs`) and one goes out when the window is back; a window only covered by another app still hears. The window turns WebKit's background throttling off, or a page covered for over four minutes is suspended and shows empty on return.

## Modules working together

A module offers, another asks, and the engine carries it, only along a link the user turned on (ADR 0008). The giver lists the offer's name in `Manifest.offers`; the asker declares a `Take`: from whom, which offer, and which of its own toggle settings allows it. `ModuleInfo.links` tells the interface why a giver could give nothing now, and `ctx.offers().unavailable` tells the asker, from a thread of its own with no lock held. At launch a module starts after those it takes from, since it may ask as soon as it starts.

`ctx.offers().ask(from, offer, input, limit, done)` returns at once, as `ctx.ai().ask` does. On a thread of its own the engine calls the giver's `offer` under the giver's lock, which only returns the work; the work runs with no lock held, may use the network and ends in an `Offered`: the answer, and what to do as it is handed over, such as recording it. Past `limit`, or if the switch was turned off meanwhile, nothing is handed over and that is not run. There is no API method for an offer.

A giver may also say that something new came, never what: `ctx.offers().news(offer)`, which may be called holding the giver's own lock (ADR 0014). On a thread of its own, holding no lock but each asker's in turn, the engine calls `Module::news(from, offer)` of every module the user allowed to take it; what is said again before it was delivered is delivered once. An asker hears it once also when it starts and when the switch is turned on. It does nothing slow there, and asks by itself.

## One API

`talaria_core::api::dispatch(engine, caller, method, params)` is the whole API, and `METHODS` beside it lists every method. A `Caller` says who is asking: a paired device's id (none for the engine's own), its name, and for a companion the number it gave the change. `Caller::here(engine)` is the engine's own device.

Core answers the device methods (`devices_list`, pairing, removal, browser access) with `prerequisite`; a host with a link calls `Link::dispatch`, which answers them and passes the rest to core. TypeScript types are generated from the Rust types; a test fails when they are stale.

| Who | How a call reaches the engine |
|---|---|
| The Mac's own window | Tauri command `call`, then `Link::dispatch` |
| A paired phone | Tauri command `call` on the phone, `Companion::call`, TLS to the Mac, `POST /call` |
| A paired browser | `POST /call` over Tailscale HTTPS, to a listener on 127.0.0.1 |
| The Sandbox dev server | `POST /call` on 127.0.0.1, then `Link::dispatch` |

## Activity

The engine writes it, modules do not (ADR 0003). It is `activity.db` in the data folder (SQLite, WAL, schema version in `user_version`; `db.rs` opens it and `ai.db`).

- Every changing method stores a `started` entry before the change runs and completes it after. If it cannot be stored, the change does not run. A refusal (validation, not found, prerequisite) leaves no entry; a failure or panic is kept as failed; what is still `started` at launch becomes unconfirmed.
- A companion's request number is kept with its entry, so a change asked for twice runs once, also after a restart. Answers are kept for seven days.
- Reading, and the settings that only lay out the window, are not recorded.
- Modules add what they do by themselves with `ModuleContext::record`, or `record_undoable` where it can be taken back, and `record_for` where it follows from what a device asked; the link uses `Engine::note`, and `Engine::recorded` for a change it makes itself.
- Entries name people and subjects, never message bodies, setting values, secrets or an error's technical detail.
- An entry holds the module's undo token. A module's data being removed takes its entries with it, and leaves one that says so.
- A database that cannot be read is moved aside, a new one is started, and the user is told.

Locking: a module's own lock is taken first, and the settings or Activity lock only briefly inside it. Neither is held while calling a module or the change listener. A slow change in one module does not hold up another's.

## Contracts

Companions and the Mac are updated separately. `make bindings` writes, for the API and for each module, the first 12 hex digits of the SHA-256 of its generated TypeScript, into `contracts.rs` for Rust and `CONTRACT` for the interface. The engine reports them in `EngineInfo.contract` and `ModuleInfo.contract`. A device whose own differs says so instead of showing data it may misread, and drops that module's saved answers. A test fails when the files are stale.

## Companion and browser transports

`docs/companion-link.md` is the contract, ADR 0002 the reasons. Only the companion connects.

- **Android**: TLS 1.3 between two self-signed Ed25519 keys learned at pairing. It tries every address it knows (Wi-Fi, `.local`, Tailscale), is told of changes by a stream, and keeps an encrypted, read-only saved copy whose key is in the Android Keystore. A change whose answer is lost is asked for again under the same number.
- **Browser**: the Mac serves the interface itself, only over Tailscale HTTPS, and recognises the browser by a cookie whose hash it stores. It keeps no saved copy. Tailscale is run through its command-line tool, and only our own HTTPS port is ever added or removed.

## The local network on Android

The app targets SDK 36 and reaches the Mac over the home network without asking. The manifest removes `ACCESS_LOCAL_NETWORK`, which Tauri's library would otherwise add. When `targetSdk` becomes 37, that permission is enforced:

1. Delete the `tools:node="remove"` line, so it is declared.
2. Ask for it at run time, before the first connection to a home address or `.local` name, at pairing.
3. Design the refusal: say what cannot be reached and how to allow it. Check on a real phone whether the Tailscale address still works without it.
4. Check pairing, reconnecting after a change of network, and an update of an already paired phone.

## AI

Connections, the default and each module's choice belong to the engine and live in the `[ai]` table of the settings file. Core only knows the `AiRunner` trait; `talaria-ai` implements it and the host passes it in with `Engine::open_with_ai`.

A module asks with `ctx.ai().ask(request, done)`. It returns at once and `done` is called once, on another thread, with the answer or a readable reason. Never wait for AI inside `act` or `query`: the module's lock is held there. An `ai` error is kept in Activity as a failure, but does not mark the module as failed. At most two requests that may only answer run at a time, and beside them one with full access, so a long piece of work neither holds up a quick answer nor waits behind it. Turning a module off stops its own.

Keys are owner-only files, one per connection, on the engine only. No API answer, Activity entry, error or log holds a key, a token or a token file's content. Every request says what the AI may do (`AiAccess`, ADR 0005). `Full` runs a command-line tool with every permission prompt off, in the module's folder. `Answer` gives it no tools and an empty folder of its own. Command Code is instead denied every tool by a settings file in that folder (ADR 0022). Use `Answer` for text written by someone else; the one exception is the Auto Apply session, which reads the pages it fills and the mail with a sign-up code (ADR 0007, 0009). A `Full` request may also name `bounds` (`AiBounds`): the only tools there are and the commands and reads refused. Claude alone can be held to them, and then loads none of the user's own instructions, settings, hooks, plugins or MCP servers; any other tool, and an endpoint, is refused. `access` in `crates/talaria-ai/src/tools.rs` is the one place that says how, and `tests/access.rs` there checks it against the installed tools.

A request may name a listener (`AiListener`) for the text of the answer as it arrives: a tool's words only, never its thinking or what it runs. Only Claude streams them; any other calls it never. It is called on a thread of its own, so one that is slow or panics does not harm the run. What it hears is in no record of the engine's.

A listener may also hear what the run has used so far (`AiListener::with_usage`). Claude is then asked for partial messages, and `talaria-ai` prices each message's tokens from its own list (`prices.rs`, dated); a model that is not in it leaves the whole run without dollars. The bill Claude gives at the end takes the estimate's place. A run that is stopped, times out or fails never gets one, so its report holds the estimate, marked as such.

A command-line tool that reports tokens and no dollars has them worked out from the same list, also marked. The model that answered is priced, or else the one asked for. A run's total cannot say how long any one message was, so it is priced as short ones are; a service that charges more at some hours is priced by when the run started. A cost the tool reported always wins, and an endpoint is never priced, since a local server may use the same model names.

### The record of requests

`ai.db` in the data folder, opened and recovered as `activity.db` is. The hub writes it, so no module can forget: a row when a request is made and its end when it is over, also for connection tests. If the row cannot be stored the request does not run, and a request naming a purpose that is not in `Manifest.ai_purposes` is refused. What is still open at launch was interrupted.

It holds no text of a prompt or an answer, also none a listener heard, no person's name and no address: what a module or a service gives is kept only if it is a number or a short code. A count of tokens that was not reported is empty, not zero, and so is the cost. A cost Talaria worked out is kept with `usd_reported` 0, counted in the totals and marked as worked out. A runner says what it learned about a run through `AiRunner::run_reporting`; a module says what became of an answer with `Ai::fate`. Removing a module's data keeps its rows without their item and job. `ai_usage` and `ai_requests` read it for Settings, AI: `ai_usage` gives a period's totals, and the same requests grouped by module and purpose, by model, by connection and by day and module, each adding up to the total. Auto Apply keeps what each application cost, by what it was for, on the job itself; its `costs` query sums those by the month an application was sent, or else last changed.

## Platforms

The same app is built for macOS and Android. The Mac can be the engine. A phone cannot, so the production Android app is a companion of a Mac, and until it is paired it reports `no_engine` and explains what is missing. The Sandbox app can also run its sample modules on the device itself on every platform, so the full interface can be used on a phone with no Mac.

`EngineInfo.platform` describes the engine. Layout, keys and menus follow the device the interface runs on, which the transport reports.

Every error crossing the API is `{ code, message, details? }`. `message` is written for the user.

## Interface

`ui/src/shell` owns the sidebar, header, landscape, modal frame, lists, command menu and toasts. A module folder supplies its list rows and modal content, and may instead draw a screen, a full page for one item and a bar of its own, as Auto Apply does with its table, job page and live bar. `ui/src/lib/client` is the only code that knows which transport is in use: Tauri, a paired browser, or the dev server.

A change names the modules it touched, and only those are read again, with Home and the list of modules; what is still owed is carried over to the next reading if one is overtaken. On a cold start the first screen does not wait for the other modules, which show that they are loading until read. Nothing in the interface animates without end while the screen is otherwise still: on a phone that alone takes a whole core.

## Settings

One versioned TOML file in the data folder, a `[core]` table and one table per module. Writes go to a temporary file and are renamed into place. A file that cannot be read is moved aside, defaults are used, and the user is told. Unknown keys are kept.
