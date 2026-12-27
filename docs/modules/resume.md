# Resume

Keeps what the user has done as highlights, and writes one-page resumes from them: one per kind of role, and one for a posting. It does not write cover letters, prepare interviews or find jobs.

## Decisions

| Question | Answer |
|---|---|
| Needs | Nothing to be turned on. Writing needs an AI connection; reading a repository needs Claude. What is missing is said where it matters |
| Holds | About you, entries, highlights, what was told word for word, skills, kinds of role, every page with its PDF, gaps. In `resume.db` and `pages/` in its folder |
| Secrets | None |
| AI | `tell`, `wants`, `write`, `judge`, `change`: `AiAccess::Answer`. `repo`: `Full`, held to reading (below) |
| Leaves the Mac | What was told, highlights and postings, to the AI connection. A page, to Auto Apply when allowed |
| By itself | Nothing. Work starts when the user or Auto Apply asks |
| Waiting items | None |
| Home | Resumes tailored this week |
| Undo | Every change to highlights, entries, skills and pages, also after a restart |
| Removing its data | Deletes everything above. What Auto Apply sent stays with Auto Apply |

## Telling

One box takes anything about the user's work, a repository or a PDF or text file. The words are kept as said. AI answers with changes: new entries and highlights, changes to those there are, skills. Code applies them, marks them new or changed, and the telling says what it did in one line, with Undo for all of it.

- A missing part stays blank. A highlight has at most one open question, about what would sell it most: the result, the scale, the user's part. Skipped, it is not asked again.
- AI adds nothing the user did not say. A number in a highlight must stand in what was told, in the highlight already, or in the repository read.
- **Estimates**: when what was told gives the inputs, AI suggests a number with its working. It is not used until accepted, as suggested or changed.
- **Reads as** is a sample line of each highlight, made in the same request. It is shown to the user and never sent.

A repository is read by Claude with `Read`, `Glob` and `Grep` alone, in its folder, with files that hold keys refused. What it finds are suggestions: each is kept or dropped. Update reads it again and suggests only what is new or no longer true.

## A page

1. **Wants.** From the posting, or the kind of role: what is wanted, most first, each a must or not, with the posting's word for it. Only this list goes on.
2. **Write.** From wants and highlights: headline, summary, rows of skills, lines. Each line names its highlight, has a long and a short wording and a rank, and there are more than fit. Each want is met by lines, a skill, a stretched skill, or is a gap.
3. **Check.** Code. A number, or a name of a skill known from the highlights or the wants, must be in the line's own highlight; otherwise the line is left out. A stretched skill must name a skill the user has, and is not one they struck. Employers, titles, dates and years of work come from the entries.
4. **Fit.** Code chooses lines and wordings, draws, measures, and repeats: one page, full, no row that ends on a few words. Every job has a line. Lines the user pinned stay.
5. **Judge.** AI reads the page beside its highlights and says what a recruiter would miss and which lines claim more than their highlight. Those lines are left out. With faults that matter, the page is written once more, and the better one is kept.
6. **Kept**, with the PDF, wants, gaps and stretched skills.

A page never changes by itself. When highlights changed since, it says so and offers Make again.

**Changing a page.** A line is edited in place, taken out, or swapped for one that did not fit; the page is fitted and drawn again, without AI. The user's own words are not checked. Or the user says what to change, sees old against new, and keeps or drops it. A wording the user wrote is preferred for that highlight later.

## For Auto Apply

The offer `resume`, allowed by "Use resumes from Resume" in Auto Apply:

```json
{ "job": "14", "company": "Maplewood", "title": "Backend Engineer", "posting": "...", "tailor": true }
{ "name": "Backend Engineer at Maplewood", "file": "<PDF as base64>", "text": "...", "stretched": ["Java"], "general": false, "why": null }
```

Asked again for a job it made a page for, it hands over that page. When a page cannot be tailored, or `tailor` is false, the general resume whose kind fits the title is handed over, made first if there is none, and `why` says why it is not tailored. It takes up to ten minutes. With no name or no highlight, `offer_ready` says what is missing.

## Worth adding

Gaps of tailored pages, counted over the last twenty, most wanted first, three at most. Told, it becomes a highlight or a skill. Dismissed, it never returns.

## Activity

| When | Title | Detail |
|---|---|---|
| Told | Told about your work | The entries touched, or "a repository" |
| Made | Resume made | The kind of role, or title at company |
| Could not be made | Resume not made | The same |
| Changed by the user | Highlight changed, Line changed, Skill struck, and so on | The entry's or page's name, never the text |
| Handed over | Resume handed to Auto Apply | Title at company |
