# The engine writes Activity, modules do not

Every change to Talaria goes through the engine, so the engine writes Activity itself: an entry is stored as started before a change runs and completed with its result afterwards. If the entry cannot be stored, the change does not run. A module cannot forget to record what the user asked of it; it adds entries only for what it does by itself.

The same entry holds the number a companion gives each change, so a change whose answer was lost can be asked for again and happens at most once, even if the Mac restarted in between.

## Considered options

- **Each module keeps its own list**, as at first: rejected. The lists differed, disappeared on restart and depended on every module remembering.
- **Deriving Activity from a change log when it is read**, as Mnemora does: rejected. Mnemora has many ways to write data and needs full copies of it for merging. Here there is one way in and nothing to merge.

## Consequences

- Entries name people and subjects but never hold message bodies, setting values or secrets.
- Removing a module's data removes its entries too, leaving one that says so.
- An undone change keeps its entry, marked as undone.
- A change interrupted by a crash stays in Activity as not confirmed.
