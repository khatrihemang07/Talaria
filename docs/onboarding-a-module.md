# Onboarding a module

One module at a time. Decide first, show it second, build it third. Read `docs/architecture.md` and `design/DESIGN.md` before starting.

## 1. Decide, with the user

Settle these in a discussion and record the answers in the module's own document, `docs/modules/<id>.md`. Do not assume any of them.

| Question | Why it matters |
|---|---|
| What is it for, in one sentence? What is it not for? | Keeps it small. |
| What does it need: an account, a file, AI, another device? | These become its prerequisites. |
| What does it store, where, and for how long? | Mail and money are private. State what never leaves the Mac. |
| Where do secrets go? | Never in settings, logs or the repository. |
| What does it do by itself, and how often? | Talaria is meant to be mostly automatic. |
| When may it stop and wait for the user? | A waiting item is only for something it cannot settle itself. |
| What reaches other people or moves money? What limits apply? | Mistakes there cannot be undone. |
| What can be undone, and for how long? | Every action says so honestly. |
| Which figures does it offer Home? | At most one figure, one line and one bar. |
| Does it react to another module, or offer something to one? | Modules never import each other. See below. |
| What does it show with no connection, no data, or on a phone? | These states are designed, not left over. |

## 2. Show it

Add the module to the Sandbox with invented data and agree on its list, its items and its settings there, before any real account is connected.

## 3. Build it

1. `crates/modules/<id>/`: a crate implementing `Module`. It depends on `talaria-core` and nothing else of Talaria's.
2. `manifest()`: id, name, description, prerequisites, settings. The id is permanent: it names the data folder and the settings section.
3. `start` and `stop`: background work begins and ends here. `start` must cope with being called again after a failure. Call `ctx.changed()` when something new should appear.
4. `home`, `query`, `act`, `undo`: test-first, through `talaria_core::api::dispatch`.
5. Register it once in the app's module list, and once in `ui/src/modules/index.ts`.
6. `ui/src/modules/<id>/`: its rows, what the modal shows, and its actions. The shell owns everything else.
7. `make bindings`, then `make test` and `make lint`.

## 4. Check it

- Turn it on, off and on again. Remove its data. Restart.
- Break it on purpose: no network, wrong password, a full disk, a panic. The rest of Talaria must carry on, and the reason must be readable.
- Look at every screen on the Mac and on an Android phone, light and dark, by keyboard and by touch.
- Search the logs and the repository for real data. The repository is public.

## Modules working together

Not built yet, on purpose. The direction: a module offers something ("an interview was proposed"), another may react, and the user allows each such link once. Decide it with the first pair of modules that needs it, and record it as an ADR.
