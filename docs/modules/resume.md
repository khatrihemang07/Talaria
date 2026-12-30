# Resume

Keeps what the user has done as highlights, and writes one-page resumes from them: one per kind of role, and one for a posting. It does not write cover letters, prepare interviews or find jobs.

## Decisions

| Question | Answer |
|---|---|
| Needs | Nothing to be turned on. Writing needs an AI connection; reading a repository needs Claude. What is missing is said where it matters |
| Holds | About you, entries, highlights, what was told word for word, skills, kinds of role, every page with its PDF, gaps. In `resume.db` and `pages/` in its folder |
| Secrets | None |
| AI | `tell`, `wants`, `pitch`, `write`, `fill`, `judge`, `change`: `AiAccess::Answer`. `repo`: `Full`, held to reading (below) |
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

1. **Wants.** From the posting, or the kind of role: what is wanted, most first, each a must or not, with the posting's word for it, and up to three of the posting's terms a recruiter would search for, of 40 characters at most. Never years, degrees or places; code drops a term that is only years or a degree. A term is a noun for a method, field or kind of work, never praise or description. With them, what the company does and what the hire is for, both empty for a kind of role. Only this brief of the job goes on: the posting is never sent again. A posting with fewer than three wants that are not only places, years or degrees is not tailored: it says too little, and nothing more is asked.
2. **Pitch** (`pitch`). From the brief and the whole record: the reasons to call, and an outline of entries and points, each point resting on one or more highlights of one entry, in the order they convince (ADR 0023). Code holds it to the rules: a point keeps only highlights of its own entry; a highlight is told by one point, the one with the better order; a line the user worded stands alone as its own point, and where the pitch named none of its highlights it is only offered as spare, never cut; every job has a point, and two projects where there are two, its first highlight with something done standing in where the pitch left one out; at most twenty points. Where nothing of the pitch holds, the page is not made.
3. **Write.** The whole page at once from the outline: headline, summary, rows of skills, what was used at each entry, and a line for each point in two wordings (two rows at most, and one). A line of a project is understood without knowing the project. An accepted estimate is a true figure. Each want is met by lines, a skill, a stretched skill, or is a gap, and only the writer says what is a gap: a degree covers its fundamentals. Requests take two minutes at most, writing four, the rewrite three.
4. **Check.** Code. AI gives with each line, the headline, the summary and each row every language, tool, framework, product, employer or client named in it. Each must be in one of the line's own highlights, or for the rest among the user's skills, entries and allowed stretched skills; so must every number, and every name of a skill known from the highlights or the wants. What fails is left out, and a line of which no wording holds stands in the stored words of its first highlight that says something was done. A stretched skill must name a skill the user has, is not one they struck, and is never in a line of work. A row whose label may not stand is called Tools. Where the headline may not stand, it is what the user calls themselves, else their latest role, never the posting's title. Employers, titles, dates and years of work come from the entries. No request is sent sample lines, questions, marks, suggestions or estimates not accepted.
   Each job, project and research entry with a line has **Technologies:** under its head: at most nine names, shown by that entry's highlights or named by the user, never a stretched one, and as many as take one row.
5. **Two readings** at once (`judge`), of the fitted page. **Someone new** is given the brief and the page as shown, and nothing of the record: whether they would call, what they did not understand, what each line is worth, what says the same, and what they looked for and did not find. The **check** reads both wordings of every line beside its highlights, and the record, and quotes the words that claim more. A claim counts only where those words stand in the line: the line then gives way to those stored words, a summary loses the sentences that hold them (all of it when no single one does), and a headline gives way as above. Saying the person can work with a stretched skill is allowed. A line in the user's own words is not checked. A reading that fails is asked for once more; if it fails again the page is not made, as nothing unread is sent.
6. **Rewrite** (`fill`), once: the whole page goes back with what the reader said, the refused words, the rows and fullness as measured on the drawing, the accepted numbers missing, and the named wants that are not on the page, so that one close to a skill they have is listed as stretched. Code checks the answer as in 4: a line whose new wordings do not hold keeps its old ones, a line given nothing goes unless it is all that a job or one of the two projects has, and the user's own words are never changed. The check then reads the changed lines, the headline and the summary: what it refuses goes back to its old wording, and if that reading fails twice, no change is used.
7. **Fit.** Code chooses lines and wordings, draws, measures, and repeats: always one page, full. Every line starts in its fullest wording of two rows at most; a wording of three rows is used only where there is no shorter one. A project has three lines at most. While it does not fit at the closest spacing, the last line in the order is shortened, then dropped; never one the user pinned, the best of a job, or the best of the two best ranked projects. Room that is left goes to longer wordings in order, then to dropped lines that fit whole. Lines of an entry stand in order. A bullet's wording is preferred when it fills three quarters of its last row; a full page matters more than full rows. The summary is cut at a sentence to about 420 characters. When what may not be dropped does not fit: shortest wordings, then only the current and latest job keep a line each, then older positions and achievements lose theirs. If it still does not fit, the page is not made and says why. Every job stays, and has a line: where the check left it none, what was done stands there in its stored words. Lines that did not fit are offered as spare; those the user took out are not.
8. **Kept**, with the PDF, wants, gaps and stretched skills, and three remarks at most: accepted numbers left out, a missing summary, faults the reader found in the user's own words, and what the reader missed, unless it names something wanted and the record or the user's skills hold all the wanted things it names.

A page never changes by itself: it is drawn with the lines and wordings it lists, also after the rules for choosing them change. A change to it, of the user's or by striking a skill, chooses them anew. Striking a skill takes it off every page at once, without AI, except those Auto Apply was given; Undo puts it back. When highlights changed since, it says so and offers Make again.

**Changing a page.** A line is edited in place, taken out, or swapped for one that did not fit; the page is fitted and drawn again, without AI. The user's own words are not checked. Or the user says what to change, sees old against new, and keeps or drops it; what AI writes there is checked as above. The drawing shown meanwhile is the page that keeping gives, only what is on it is listed as changed, and when nothing is left the change says why. A skill asked for that is not theirs comes in only as a stretched skill, else one line says nothing in their work shows it and to tell it first. A change of the user's that no longer fits one page is refused and nothing changes. A Technologies line is changed and taken out like any line, and goes with the last line of its entry. A wording the user wrote is preferred for the highlights its line rests on until what one of them says changes.

## For Auto Apply

The offer `resume`, allowed by "Use resumes from Resume" in Auto Apply:

```json
{ "job": "14", "company": "Maplewood", "title": "Backend Engineer", "posting": "...", "tailor": true }
{ "name": "Backend Engineer at Maplewood", "file": "<PDF as base64>", "text": "...", "stretched": ["Java"], "general": false, "why": null, "drawing": "<svg ...>" }
```

`drawing` is the page as SVG. While a page is made for an ask, the asker is told each step in words, such as "Deciding what to argue", "16 lines written" or "Rewriting it", and the dollars of each AI request that reported a cost (ADR 0020); a page made before says nothing and costs nothing. A request that fails or times out reports no cost.

Asked again for a job it made a page for, it hands over that page. A skill struck since is first taken out of its rows, headline and summary, and the page drawn again; what was already handed over is not touched. It answers within ten minutes: requests take two minutes at most, writing four, the rewrite three, and tailoring five and a half. Where the time runs out during the rewrite, the page as reviewed is handed over, tailored. When a page cannot be tailored, or not in time, or `tailor` is false, or the posting says too little, the general resume whose kind fits the title ("artificial intelligence" reads as AI, "machine learning" as ML) is handed over, made first if there is none, and `why` says why it is not tailored. With no name or no highlight, `offer_ready` says what is missing.

## Worth adding

A gap is something telling can fill: never years of experience, a degree, notice, location or a work permit. Only the writer names gaps: a term missing from the page makes none by itself. A want that is no named thing counts as shown only when the writer names the line or row that shows it and that stands on the page. A want that names several things, such as Java or Go, is met by any one of them.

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
