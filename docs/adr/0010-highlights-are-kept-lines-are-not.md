# Highlights are kept, lines are not

Resume keeps what the user did as highlights and writes a page's lines from them for each reader. There is no master resume. The two tools it replaces kept one, four pages that nobody received: its lines went stale without notice, and tailoring could only choose among them, so pages read as generic.

A line names the one highlight it comes from, so code can check its numbers, names and skills against that highlight alone. ADR 0023 replaces this: a line may rest on several highlights of one entry.

## Considered options

- **Finished lines to pick from**: predictable wording, but weak pages, and a second thing to keep right.
- **Loose facts**: nothing is lost, but what belongs together is worked out anew for every page, and the user cannot read hundreds of them.
- **Reading repositories and notes for each page**: always current, but slow, different every time, and blind to work that has no repository.

## Consequences

- Two pages word the same work differently. Wording the user fixed is kept and preferred.
- A page is a record: later changes to highlights do not change it.
