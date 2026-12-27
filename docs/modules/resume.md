# Resume

Keeps what the user has done as highlights, and writes one-page resumes from them: one per kind of role, and one for a posting. It does not write cover letters, prepare interviews or find jobs.

## Decisions

| Question | Answer |
|---|---|
| Needs | Nothing to be turned on. Writing needs an AI connection; reading a repository needs Claude. What is missing is said where it matters |
| Holds | About you, entries, highlights, what was told word for word, skills, kinds of role, every page with its PDF, gaps. In `resume.db` and `pages/` in its folder |
| Secrets | None |
| AI | `tell`, `wants`, `write`, `fill`, `judge`, `change`: `AiAccess::Answer`. `repo`: `Full`, held to reading (below) |
| Leaves the Mac | What was told, highlights and postings, to the AI connection. A page, to Auto Apply when allowed |
| By itself | Nothing. Work starts when the user or Auto Apply asks |
| Waiting items | None |
| Home | Resumes tailored this week |
| Undo | Every change to highlights, entries, skills and pages, also after a restart |
| Removing its data | Deletes everything above. What Auto Apply sent stays with Auto Apply |

## Telling

One box takes anything about the user's work, a repository or a PDF or text file. The words are kept as said. AI answers with changes: new entries and highlights, changes to those there are, skills. Code applies them, marks them new or changed, and the telling says what it did in one line, with Undo for all of it.

- A highlight added by hand needs what was done. An entry cannot end before it starts. A kind of role or a skill that is there already is not added again, and a skill is at most 40 characters. A telling that failed can be removed for good, with its file.
- A missing part stays blank. A highlight has at most one open question, about what would sell it most: the result, the scale, the user's part. Skipped, it is not asked again.
- AI adds nothing the user did not say. A number in a highlight must stand in what was told, in the highlight already, or in the repository read. A share matches only a share and a multiple only a multiple; "hundreds" and "thousands" need a number of that size; "half", "doubled" and "10x" count as numbers. A tool is kept only if a word of its name was said or it is a skill already there, and a month only if a month was said, else the year alone. What a repository suggests is exempt from those two: the user decides on it.
- **Estimates**: when what was told gives the inputs, AI suggests a number with its working. It is not used until accepted, as suggested or changed; a changed number has "Your own number" for its working.
- **Reads as** is a sample line of each highlight, made in the same request. It is shown to the user and never sent.

A repository is read by Claude with `Read`, `Glob` and `Grep` alone, in its folder, with files that hold keys refused. What it finds are suggestions: each is kept or dropped. It never changes an entry's own details. An entry made for a repository goes again when all its suggestions are dropped and nothing else is in it. Update reads it again and suggests only what is new or no longer true.

## A page

1. **Wants.** From the posting, or the kind of role: what is wanted, most first, each a must or not, with the posting's word for it, and up to three of the posting's terms a recruiter would search for, of 40 characters at most. Never years, degrees or places; code drops a term that is only years or a degree. A term is a noun for a method, field or kind of work, never praise or description. Only this list goes on.
2. **Write.** From wants and highlights: headline, summary, rows of skills, lines. Each line names its highlight, has a long wording (two full rows, 205 to 222 characters) and a short one (one row, 92 to 108) and a rank, and there are more than fit. A highlight with too little to tell is written shorter, never padded. An accepted estimate belongs in both wordings of the highlight's best line. A want's terms are used exactly where they are true and read naturally. A change is said once. A bullet AI writes ends without a full stop. Each want is met by lines, a skill, a stretched skill, or is a gap.
3. **Check.** Code. AI gives with each line, the headline, the summary and each row every language, tool, framework, product, employer or client named in it. Each must be in the line's own highlight, or for the rest among the user's skills, entries and allowed stretched skills; so must every number, and every name of a skill known from the highlights or the wants. What fails is left out. A stretched skill must name a skill the user has, is not one they struck, and is never in a line of work. Where the headline may not stand, it is what the user calls themselves, else their latest role, never the posting's title. Employers, titles, dates and years of work come from the entries. The writer is sent no sample lines, questions, marks, suggestions or estimates not accepted.
4. **Fit.** Code chooses lines and wordings, draws, measures, and repeats: always one page, full. Each entry of the main section, Experience or Research, keeps its best line; with neither, there is none. Then come the best lines of the two best ranked projects, and after them every line of any entry by rank. A bullet's wording is preferred when it fills three quarters of its last row, a row of one too; where none does or has room, the fullest is used. A summary or a row of skills only avoids ending on a few words. Then the bullets still short of three quarters are sent to AI once, all together, each with its highlight and the room left (`fill`), except words the user wrote or pinned. A rewording is checked as a line is, must keep the numbers the line had, and is added as one more wording; the page is fitted again. Where the reading then finds that wording claims more than its highlight, it alone goes and the line keeps its own. If the request fails, the page stays as it was. The summary is cut at a sentence to about 420 characters. When it does not fit: shorter wordings, then only the current and latest job keep a line each, then older positions and achievements lose theirs. If it still does not fit, the page is not made and says why. Every job stays, and has a line: where the check or the reading left it none, what was done stands there in its stored words, with its result when that fits. Lines the user pinned stay. Lines that did not fit are offered as spare; those the user took out are not.
5. **Judge.** AI reads the page beside its highlights and says what a recruiter would miss and which lines claim more than their highlight. Those lines are left out, and a headline so judged gives way as above. A reading that fails is asked for once more; if it fails again the page is not made, as nothing unread is sent. Calling a thing by its ordinary kind is no false claim. Code then looks for two things: the first number of each job highlight's accepted estimate, on one of its lines on the page, and a term of each must the writer said is shown; a term in the head of an entry counts. The page keeps three remarks at most, numbers left out first; the second writing is told of everything, ten at most, missing terms among them. With something missing, or faults that matter, the page is written once more, and the better one is kept: fewest false lines, then least missing. No second writing is started once five elevenths of tailoring's time, 150 seconds, have gone.
6. **Kept**, with the PDF, wants, gaps and stretched skills.

A page never changes by itself: it is drawn with the lines and wordings it lists, also after the rules for choosing them change. A change to it, of the user's or by striking a skill, chooses them anew. Striking a skill takes it off every page at once, without AI, except those Auto Apply was given; Undo puts it back. When highlights changed since, it says so and offers Make again.

**Changing a page.** A line is edited in place, taken out, or swapped for one that did not fit; the page is fitted and drawn again, without AI. The user's own words are not checked. Or the user says what to change, sees old against new, and keeps or drops it; what AI writes there is checked as above. The drawing shown meanwhile is the page that keeping gives, only what is on it is listed as changed, and when nothing is left the change says why. A skill asked for that is not theirs comes in only as a stretched skill, else one line says nothing in their work shows it and to tell it first. A change of the user's that no longer fits one page is refused and nothing changes. A wording the user wrote is preferred for that highlight until what the highlight says changes.

## For Auto Apply

The offer `resume`, allowed by "Use resumes from Resume" in Auto Apply:

```json
{ "job": "14", "company": "Maplewood", "title": "Backend Engineer", "posting": "...", "tailor": true }
{ "name": "Backend Engineer at Maplewood", "file": "<PDF as base64>", "text": "...", "stretched": ["Java"], "general": false, "why": null }
```

Asked again for a job it made a page for, it hands over that page. A skill struck since is first taken out of its rows, headline and summary, and the page drawn again; what was already handed over is not touched. It answers within ten minutes: a request to AI takes two minutes at most and tailoring five and a half. Where the time runs out during a second writing, the first one is handed over, tailored. When a page cannot be tailored, or not in time, or `tailor` is false, the general resume whose kind fits the title is handed over, made first if there is none, and `why` says why it is not tailored. With no name or no highlight, `offer_ready` says what is missing.

## Worth adding

A gap is something telling can fill: never years of experience, a degree, notice, location or a work permit. A want that is no named thing counts as shown only when the writer names the line or row that shows it and that stands on the page, and, where the want has terms, one of them is on the page. A must whose terms are all missing is a gap, with a question, unless the writer asked about it already.

Gaps of tailored pages, counted over the last twenty, most wanted first, three at most. Told, it becomes a highlight or a skill. Dismissed, it never returns.

## Activity

| When | Title | Detail |
|---|---|---|
| Told | Told about your work, with the entries the detail does not name | The entry told on, or "a repository" |
| Asked for | Resume being made, reworded when done, with Undo | The kind of role, or title at company |
| Made | Resume made | The kind of role, or title at company |
| Could not be made | Resume not made | The same |
| Changed by the user | Highlight changed, Line changed, Skill struck, and so on | The entry's or page's name, never the text |
| Handed over | Resume handed to Auto Apply | Title at company |

A page asked for by the user is one entry. Where the entry could not yet name the job, its title does ("Resume made: Backend Engineer at Maplewood"). A page that could not be made offers no Undo. A page made for Auto Apply is recorded when done. Removing a page that was being made and undoing that gives one that can be made again. Undo offers of a database that was set aside no longer work.
