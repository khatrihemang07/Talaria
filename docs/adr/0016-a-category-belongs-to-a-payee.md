# A category belongs to a payee, and nothing derived is stored

What payments are for is said once for a payee and holds for all their payments, past and to come. One transaction can be given a category of its own. There are no rules, no subcategories and no category stored on a transaction by the module itself: a payee's name, its category, transfers and what repeats are worked out from what the statements printed, and only what the user chose is kept.

The app this replaces had 67 categories in two levels, an ordered list of rules, picks for payees and for transactions, and merging and splitting of payees. The user found it overwhelming. In their data about twenty payees hold nearly all the money that needs sorting.

## Considered options

- **Rules the user writes**: rejected. They answer cases that hardly occur, and nobody can tell which rule decided.
- **Subcategories**: rejected (superseded by ADR 0025). Opening a category shows its payees, which can be renamed, such as "Maid" or "Rent".
- **Storing what was worked out**: rejected. It drifts from the statements, and every better rule needs old data changed.

## Consequences

- What was worked out is a cache that can be thrown away and made again.
- The user's choices hang on a payee's identity, so how that is worked out may only change in ways that keep them, or must carry them over.
