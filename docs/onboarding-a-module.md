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
| Does it use AI? On whose text, and what may the AI do? | Choose `Answer` (no tools) or `Full` (everything you can do on the Mac) for each request (ADR 0005). Text written by someone else gets `Answer`. |
| What does it do by itself, and how often? | Talaria is meant to be mostly automatic. |
| When may it stop and wait for the user? | A waiting item is only for something it cannot settle itself. |
| What reaches other people or moves money? What limits apply? | Mistakes there cannot be undone. |
| What can be undone, and for how long? | Every action says so honestly. |
| What does Activity say for each action and each thing done by itself? | It is kept, and read on every paired device. |
| Which figures does it offer Home? | At most one figure, one line and one bar. |
| Does it react to another module, or offer something to one? | Modules never import each other. See below. |
| What does it show with no connection, no data, or on a phone? | These states are designed, not left over. |

## 2. Show it

Add the module to the Sandbox with invented data and agree on its list, its items and its settings there, before any real account is connected.

## 3. Build it

1. `crates/modules/<id>/`: a crate implementing `Module`. It depends on `talaria-core` and nothing else of Talaria's.
2. `manifest()`: id, name, description, prerequisites, settings. The id is permanent: it names the data folder and the settings section.
   - `ai_purposes`: everything the module uses AI for, each with a permanent id. A request naming another is refused, and the AI record is kept by these.
   - `quiet_acts`: actions Activity does not record, because they change nothing worth reading later or the module records their result itself, such as a file saved in the background. A quiet action keeps no request number, so it must be safe to run twice.
3. `start` and `stop`: background work begins and ends here. `start` must cope with being called again after a failure. Call `ctx.changed()` when something new should appear.
4. `home`, `query`, `act`, `undo`: test-first, through `talaria_core::api::dispatch`. What they owe Activity and companions is below.
5. Register it once in the app's module list, and once in `ui/src/modules/real.ts`, with a phrase of its screens in `ui/scripts/check-production.mjs`: the Sandbox shows it either way, the real app only then.
6. `ui/src/modules/<id>/`: its rows, what the modal shows, and its actions. The shell owns everything else, unless the module draws its own screen, page and bar, which the shell then makes room for. The settings the manifest declares are drawn by the shell, grouped by `SettingDef.group`. For settings of its own the module gives:
   - `settings`: a component drawn on its settings page. It receives `subpage` (null on the page itself) and `rest`, which draws the manifest's settings; the page renders `rest` where they belong, and a subpage does not.
   - `subpages`: the name of each subpage by id. A subpage is reached by a `LinkRow` whose line says what is inside and what needs attention, at `modulePane(id, subpage)`. Its own heading is for screen readers only (`sr`): the header already shows the name.
   - `settingsRows`: the name of each row the component draws, with the `subpage` that holds it, so settings search opens the right place. A list's button opens a subpage with `settings: '<subpage>'`.
7. `make bindings`, then `make test` and `make lint`.

### Activity

The engine records every `act` and `undo` itself. The module supplies the words, and records only what nobody asked for.

- **Every `Change`** has a `title` (what was done, such as "Replied"), a `detail` (to whom or about what, such as the sender and subject) and, where there is one, the `item` it opens. Title and detail are also what Activity is searched by.
- **Background work** (a check, a sync, an automatic filing) is recorded with `ctx.record(Note { kind, title, detail, item, failed })`. Never record from `act` what the engine already records. Record outcomes worth reading later, not every idle poll. Where the user can take it back, use `ctx.record_undoable(note, token)`: its entry offers Undo like an action's, and `undo(token)` answers it. Where it follows from something a device asked for and finishes later, such as a file added and read afterwards, keep `ctx.asker()` from the `act` and record it with `ctx.record_for`, so that the entry says whose it was.
- **A repeated failure** is counted on one entry when its kind and title stay the same and nothing else of the module's came between. Keep the changing part (a time, a reason) in `detail`.
- **Never** put a message body, a draft, a setting's value, a password, token or key, or text copied from a server's response into `title`, `detail`, a result message or an error message. All of them can be stored. An error's `details` is not stored, so technical text belongs there.
- **An outcome known only later** (a send that may still fail): title the entry for what is true now, and reword it with `ctx.amend(token, title, undoable)`, which also withdraws or offers its Undo. A module can amend only its own entries, found by the token its action returned.
- **Refusals** (`validation`, `not_found`, `prerequisite`) must mean nothing happened: they leave no entry and may be run again. After a partial change, return another error.
- **Undo**: set `undo_survives_restart` to true only if a token still works after the Mac restarts, because what it needs is on disk. Otherwise the engine drops the module's offers each time it starts. Answer `not_found` for a token that can no longer be honoured.

### Lists and items

A phone reads everything over the link and keeps what it read. So a screen's `load` asks only for lists, a page at a time where they can grow, and an item is read when it is opened. A list never carries bodies. Mail is the example: a screen's `open(query, id)` reads one conversation when it is shown, `shown(id)` names the quiet change to make then (marking it read), and `arriving(value)` says that something is still on its way, so it is read again soon.

### Contracts

Set `Manifest.contract` to the module's constant in the generated `contracts.rs`, and export the generated `CONTRACT` as the screen's `contract`. It changes when the generated TypeScript does, so a phone that is behind says so instead of misreading.

It does not notice a change of meaning behind the same shapes: a new unit or date format, a value that newly appears in a plain string, a changed rule for an action, or new settings. When the meaning changes, change the shape too, for instance by renaming the field.

## 4. Check it

- Turn it on, off and on again. Remove its data. Restart.
- Read Activity after each action, each undo and a failure of the background work. Search `activity.db` for a message body and a secret: neither is there.
- Use it on a phone connected to the Mac Sandbox: every screen and action, Undo from Activity, and what is shown once the Sandbox is quit.
- Break it on purpose: no network, wrong password, a full disk, a panic. The rest of Talaria must carry on, and the reason must be readable.
- Look at every screen on the Mac and on an Android phone, light and dark, by keyboard and by touch.
- Search the logs and the repository for real data. The repository is public.

## Modules working together

A module offers something, another asks for it, and the user allows each such link once (ADR 0008, and "Modules working together" in `docs/architecture.md`). The first pair is Mail and Auto Apply.

- **Giver**: name the offer in `Manifest.offers` and answer it in `offer`, taking under the lock only what the work needs. Say in `offer_ready` why it could give nothing. Hand over the least the asker needs, decide there what it may be given, and record each hand-over in `Offered`'s last step.
- **Asker**: add a toggle setting that is off by default, with one line on what it does, and a `Take` naming it. Ask only from a thread of your own that may wait. Treat what comes back as text from strangers.
- **Test** the pair apart: the giver against its own world, the asker against a fake that answers as the giver does.

Asking only is built. A module that reacts to something another did, without asking, is not.
