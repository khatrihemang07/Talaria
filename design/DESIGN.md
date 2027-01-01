# Talaria design guide

The written form of `design/reference/talaria.html`, which wins where the two differ, except on the phone: see [The phone](#the-phone), and for the settings pages: see [Settings](#settings). Values live in `ui/src/lib/design/tokens.css`, the only file that may hold a raw colour.

## Hard rules

- No font weight below 400. Nothing under 12px.
- Hover changes colour only. Nothing moves, grows or appears. It is for a mouse alone: every `:hover` sits inside `@media (hover: hover) and (pointer: fine)`, and the lint fails without it.
- Pressed on touch: rows light up after 50ms, so a scroll never flashes them; buttons shrink to 0.97.
- Only what is worth copying can be selected. Empty parts of the header and sidebar drag the Mac window.
- Fixed bars never slice content: scrolled content fades out under the header (14px mask).
- Touch targets are at least 44px at iPad and phone sizes. A settings row with a switch is all target, with one control.
- Large text, the system's or the chosen size, cuts nothing: bars grow with their content, words that carry meaning wrap (two lines), figures wrap rather than lose digits.
- Home's small cards share a line while their figures fit; a long figure takes a wider card or a line of its own.
- The field being typed in, with its button, stays in view above a sheet's footer and the keyboard; while the keyboard is up on a phone the tabs, New and module bars are gone, and its Search key puts it away.
- After an action, presses are ignored for 400ms, scrim and all, so a double press cannot reach what moved under it.
- On a narrow phone: a 56px bar with Search stays on top, gaining a small title once the large one has scrolled away; filters are a sideways row of chips; New is a button above the tabs that hides going down the page; row buttons sit the same way for a whole list; tab and rail labels break between words only and grow to 1.15 times at most, system text and chosen size together.
- Dialogs and sheets stay inside all four safe areas and fit a 400px-tall screen with header and footer in view.
- Nothing is drawn at launch until the navigation is known, for one second at most.
- A change of layout (rotating, resizing) keeps what is open, its draft and the page beneath.
- Body text contrast is at least 4.5:1; control outlines at least 3:1.
- Plain cards and lists; no decoration beyond the landscape.

## Colour

Warm off-white and stone, one deep green. Contrast is against the surface named.

| Token | Use | Light | Dark | Contrast (light, dark) |
|---|---|---|---|---|
| `--page` | Page | #fdfdfb | #1b1b19 | |
| `--side` | Sidebar, tab bar | #e9e8e2 | #151513 | |
| `--soft` | Panels, budget | #f4f3ef | #222220 | |
| `--card` / `--modal` | Lists / dialogs | #ffffff | #252522 / #2a2a27 | |
| `--text` | Text | #191917 | #eeede9 | page 17.3, 14.7 |
| `--text2` | Secondary text | #504e48 | #bab7ae | page 8.2, 8.6; side 6.8, 9.1; chip 7.2, 6.2 |
| `--accent` | Primary button, switch on, focus ring | #0e6b4b | #3cbd8d | page 6.4, 7.3 |
| `--on-accent` | Text on accent | #ffffff | #04120c | accent 6.5, 8.1 |
| `--at` | Green text (links, dates) | #0b5c41 | #6fd6ae | page 7.9, 9.8 |
| `--ctl` | Field borders, switch off | #817f76 | #8b897f | page 3.9, 4.9 |
| `--danger` on `--danger-bg` | Removing, errors | #9a2018 | #ffa59b | 7.0, 7.3 |
| `--ok` | Confirmation | #0b5c41 | #7fdab4 | modal 8.0, 8.6 |
| `--toast`, `--on-toast`, `--toast-act` | Toasts, rail tooltip, with a `--toast-line` hairline and `--toast-shadow` | white | raised stone | text 9 or more, action 6 or more |
| `--hover`, `--side-hover`, `--sel`, `--chip`, `--tint`, `--line` | States and rules | | | |

Spending categories take `--c1` to `--c4` in order.

Module tiles (`--t-mail`, `--t-apply`, `--t-money`, `--t-resume`, `--t-grey`) carry white icons at 4.9:1 or more. Chart series `--c1` to `--c4`; a chart always has a text legend. The AI usage chart has its own, `--use-1` to `--use-4` (slate blue, clay, green, plum) and the stone `--use-own`, as `--c1` to `--c4` are too alike for segments of one column: the four are told apart by colour-blind and other eyes, every pair, at 3:1 or more.

Theme follows the system unless chosen. The landscape has four lights (dawn 05 to 09, day 09 to 17, dusk 17 to 21, night), each with its own sky, four ridges and sun in both themes.

## Type

Figtree Variable, bundled. Body 15px/1.45 at weight 450.

| Role | Size / weight |
|---|---|
| Page title | 24 / 650 |
| Modal and pane title | 20 / 650 |
| Section title | 15 / 650 |
| Row title | 15 / 550, unread 700 |
| Secondary | 13.5 (`--fs2`) |
| Labels, legends | 13 / 600 |
| Key hints, tab labels, rail badge | 12 / 550 or more |
| Big figures | 26 to 36 / 700, tabular numbers |

Each device keeps its own text size: Small 0.93, Standard 1, Large 1.1, Extra large 1.2 (`--ts`), with the system's text size still applying on top. Every size above is Standard and the same on the Mac and a phone, is multiplied by `--ts`, and never goes under 12px. Phone sizes in `responsive.css` are written as what they are at Large (16.5 and 14.5 among them) divided by 1.1. A browser's touch fields are at least 16px, which it would otherwise zoom in on; the Android app's follow the size. An HTML mail keeps its own design; a plain-text mail follows the size.

## Spacing, shape, depth

- Steps of 4, 8, 12, 16, 24, 28. Content gutter 36px (24 on iPad, 8 on phone); content at most 1272px (972 when figures are hidden). `--edge` 44px aligns row text past its lead column.
- Radii: 5 to 7 small marks, 8 controls and rows, 12 cards and toasts, 16 panels and dialogs.
- Elevation: `--shadow-s` for cards and toasts, `--shadow` for dialogs, `--scrim` behind them. No other shadows.

## Motion

`--ease` cubic-bezier(.25,.8,.25,1). Hover 100ms, dialogs fade and rise 160ms, sheets 280ms in and 220ms out (faster when flicked), pages turn in 220ms, sidebar 180ms, header height 240ms. On the Mac, search unfolds from its button in 220ms and folds back into it. With reduced motion everything is instant.

## Icons

24px grid, 1.65 stroke, round caps, drawn at 18px (15px inside a 24px tile, 22px in tabs). Set in `ui/src/lib/design/icons.ts`. Home is a house; the sun means light mode. An icon alone always has a label.

## Components and states

| Component | Rules |
|---|---|
| Button | 36px. Default, primary (one per view), plain, danger. Pressed darkens; disabled is flat grey. |
| Icon button | 36px square, 44px on touch. |
| Nav item | 36px. Current: `--sel` and weight 650. Waiting count at the right; a badge in the rail, with a tooltip. |
| Theme switch | A nav item directly above Settings (in More on phones, and in the command menu). Names what you get: "Dark mode" with a moon while light is showing, "Light mode" with a sun while dark is. Saves `light` or `dark`; System is chosen in Appearance. Switches at once. |
| Row | 48px, 52px in a card, 58px on phones. Lead (dot or tile), title and one line, extra, meta. Unread: dot, bold, spoken "Unread". The row's inner button is the control. |
| Waiting list | A card; only the first action is primary. |
| Segmented, radio cards | One tab stop; arrows move and select. |
| Switch | 44 by 28, `role="switch"`. |
| Chip | 40px; pressed has a 2px accent ring and a tick. |
| Field | 40px, `--ctl` border; invalid turns danger and takes focus, with the reason beside it. |
| Figures panel | Edit reorders (buttons or drag) and hides; the panel collapses to a header button. A legend has two columns while both fit, else one; figures wrap, never cut. |
| Toast | One at a time, 4s, 8s with Undo; waits while hovered, focused or held. Swipe or drag it sideways or down to dismiss; Mac and iPad also have a close button. |
| Scrollbar | 6px, shows only while scrolling. |

## The modal

- Every item opens in the same frame: tile, module, "2 of 5", previous and next (a sideways swipe on the phone), close; title, one meta line, content; footer actions with the main one first.
- The top edge is fixed at 9vh, so content changing height never moves the header.
- Finishing an item brings the next into its place. The waiting list wraps to what was skipped; any list closes after its last. Undo puts the item back where it was.
- Going through what waits follows it as it changes: what is settled meanwhile is passed over, what begins to wait is taken in, and it closes once nothing waits, saying so. An item opened on purpose that has gone says it is gone.
- While an action is under way its main button says so ("Adding…").
- A change that is only a correction (recategorising) stays on the item.
- After finishing, Return and action keys are ignored for 400ms and while held.
- Focus is trapped inside; on closing it returns to the row shown, else its neighbour, else navigation.
- Unsent text is a draft: closing never loses it.
- Return runs the main action (⌘Return while typing), Escape leaves a field and then closes, J K or arrows step.

## Mail

| Part | Rules |
|---|---|
| Layout | Mail fills the window: Talaria's sidebar becomes the icon strip, no hills. Folders (212), the list, and at the right (320) the summary of the selected mail, which can be hidden. Return or a press on its words opens the mail in that same place at 56%; Escape brings the summary back. Under 1000 of free width the summary goes and a mail opens over the list. |
| Row | A face or logo, a headline of 2 to 6 words in weight 600, the detail in grey. Unread is weight and a dot, nothing else. To do rows have two lines, what is due, and one button that says what fits: Reply, It was me, Open, Mark paid, Done. Other rows have one line in fixed columns. |
| Faces | A sender's logo in a rounded square, else letters in one; only people are round. |
| Inbox | To do first, then Not sure where this goes, then a row for each folder that names its senders. |
| Folder | Its sections in the user's order, each in the form that suits it: bill, payment, thing with its steps, code, mail; offers folded to one row with Archive all. Banking begins with the amount to pay and the week's spending. |
| Summary | Who, the one fact that matters large, then only what that does not say: summary, facts, steps, questions to ask. At its foot Done, Not doing it and the box "Ask, or say what you decided". |
| First run | A start screen that says what is read, by what, and what never is; then how the mail would be sorted, corrected where it stands, and Turn on sorting. |
| Phone | A search field with the folders in a drawer behind it and a pencil beside it. A mail is a page: summary first, its words within the first screen, Reply by the thumb, sideways for the next. |
| Conversation | The newest mail is open; older ones are one-line rows that open. An open mail says who, to whom and when. "Open in Gmail" is a quiet link after the mail, and in the command menu. |
| A mail's own design | Drawn in its own box, never styled by Talaria nor styling it, made smaller to fit. White by day; in dark mode as the mail allows. A plain-text mail is in Talaria's type. |
| Images | Until one arrives, a calm box of its size; afterwards its description. Never a broken picture. |
| Files | Name, size, state and Save. Where it went is said under the name. |
| Reply | Who it goes to; "Reply to all" only when that changes anyone; tone, "What should it say?" and "Write with AI" only with AI. The user's words and AI's are kept apart. The field stays above the footer. |
| Sending | The mail stays in its conversation: Waiting with Undo (also after a reload and on another device), Sending, a still line saying why it is queued, or Not sent with Try again and Discard. A mail taken back reads "Not sent. You took it back." with Edit, Send and Discard. Undo and Edit put the words back in the box, once, and never over what is being written. |
| Could not fetch | A first load that failed says so, with Try again. Never an empty inbox. |
| Settings | A Google account row saying how the account stands, then Check now and Check for mail, then Folders and Reading mail (subpages), then a "Writing" group with About you and Writing tone. |
| Google account | A subpage of Mail's settings: the steps, a file button whose file is never shown, connecting, connected with the last check, signed out, the permission link, and disconnect with a confirmation. Connecting is done on the Mac. |

## Auto Apply

The clickable Table in `design/prototypes/apply/`, with replies on, mails apart from messages, and an unsure mail under Needs you only if it asks something.

| Part | Rules |
|---|---|
| Screen | Header: the live button (company and time, or Paused) and Add links. Five stage counts and one week strip, each a filter. Search, Group by Stage, Date or None, Clear filters. No extra columns at first. |
| Table | Job, State, What happened, Added, Updated; a heading's menu sorts and filters; Columns adds more. Headings and the first and last columns stay in view; only the table scrolls sideways. Groups fold; Over starts folded. |
| AI cost column | Stands after State, so a list sorted by cost has it in sight; then a phone's cards say each job's AI cost too. |
| Row | What happened is this job's own words, never a stock sentence. A button only where the job needs the user, or Start again. Ready and Queued move by dragging the handle or by the arrows, only while nothing sorts or filters. |
| Ready and Queued | Ready has ticks and Start, which never takes a job the user stopped. Queued has Pause. Open questions have a button on Needs you. |
| Phone | One short card a job, and one Sort and filter sheet; the same wherever there is no room for Job, State, What happened and a row's button, as with a phone on its side. Once seven days no longer fit, the week scrolls sideways with a whole number of days across, today among them. A page's picture opens in a sheet, fitted to its width; two fingers or a double tap zoom. |
| Add links | One large box, each line marked New, Already here or Not a link; then Wait in Ready or Start now. Review before sending, Tailor the resume (only while Resume could give one and none is chosen) and the resume. |
| Live view | Large picture, the agent's sentence, then actions with their answers; time, AI cost (an estimate, "Not known yet" until there is one, "Under $0.01" below a cent, as everywhere a cost is shown) and page; Stop, which says so once the last button was pressed. After 5 seconds with nothing new, one quiet line at the end of the steps says what is waited for and for how long; it is not read out, and its place is kept so nothing moves. While the resume is made, its steps and cost show the same way, then a picture of the page, behind a Page / Resume switch once the form has a picture. How the last job ended, then the next one. A bar with time and Stop on every other screen, above the tabs on a phone. |
| A job's window | Where it stands, with its action (for questions, only how many), the key facts and the resume, and the message box. Nothing more. Row buttons step through every job that waits. |
| A job's page | Three tabs. Job: state and action, timeline, fit, what to watch for, what was said, route, description, facts beside (with the AI cost and what it went on: reading the posting, resume, filling the form, not split, each with what later attempts took, or "all on later attempts"), and a small picture of a made resume that enlarges on press. Attempts: newest first, each with result, time and cost, and per page its pictures before and after, actions and answers. Messages. |
| Messages | The box stands on every job, in its window (the newest four, and a link to all) and on its Messages tab. While a message is read: "Reading your message", quiet, read out once. A question that waits for leave has Yes and No. "Ask me before you submit" and "Use my general resume" are under the box only on a job that has not run yet and is not set so; a choice sends its words and fills nothing in. A new line keeps the newest in sight unless the user scrolled up. What was typed stays if sending failed. |
| Heard by mail | An applied job reads Received, Asks you (also for an offer), Interview or Rejected, each with its mark, in the State column, its filter (an offer under Asks you), phone rows and the command menu; the line is the engine's. Asks you waits under Needs you with Open on its row; its window and page have Done and Open the mail, an interview Open the mail. Rejected is Over. Thirty days with no mail is only a line, "No reply". The confirmation stands where it did until a mail has something to say, then is kept with what was sent. |
| Mails | Apart from messages: in the window the newest two and "All 3 mails", on the Job tab all, newest first. Each is who, when, subject and the one sentence in quotation marks, and opens in Mail. While the Mail module is off a mail is only words and Open the mail is not offered; Done stays. No mails, no heading. |
| A mail that is probably about a job | Above the mails: "Probably about this job", the mail, why, then Yes and Another job (a list of the others, and None of these). Nothing changes before a press; each has Undo. Its row has Check only when the mail asks something. |
| Questions | Each question once, with the jobs that wait. Chips, a select beyond six options, else a field with the suggestion in it. A quiet "Saved to" line opens the choice; a replaced fact shows old and new. Return moves to the next, ⌘Return sends. What is answered goes; the rest stays. |
| Settings | Pause, "Get sign-up codes from Mail" with one line on what it does (while Mail could give nothing the line says why, and the switch can only be turned off), "Follow replies in Mail" likewise, off at first, with one line on what is handed over (while off, nothing of mails shows but this switch), "Use resumes from Resume" likewise, a waiting import (what it holds, facts to read, Accept or Discard), then a row each for Profile, Limits, Resumes and Sign-ins. |
| Settings subpages | Profile (conflicts with the value in use chosen, gaps, facts folded by group, a filter above more than 15, Import: what comes in is read through on Auto Apply's page), limits, resumes, sign-ins without passwords. |
| Home | Jobs applied to this week; no bar. |

A module may draw its own list screen, give an item a full page with Back beside the dialog, and show a bar on other screens. Its view (filters, sort, groups) stays while the user is elsewhere.

## Resume

| Part | Rules |
|---|---|
| List | "Tell it about your work" leads. Then Worth adding (three at most, each can be dismissed), Your work, Resumes, Tailored. The first time there is only one line and one button. |
| Telling | Two sides in a wide dialog: what was told and the box on the left; Highlights or Page on the right. On a phone, three tabs. What the user said stays as said, with what came of it and Undo under it. The box can be used again at once. |
| Highlight | A card: Before, You did, With, Result. A blank says "Not said yet". Then at most one question with its answer field, an estimate with its working, and "Reads as", set apart, as a resume would say it. New and Changed in words. Pressing a part edits it. |
| Page | The drawing, large, beside what can be done with it. It is white in light mode and softened in dark. Pressing a line edits it in place; on a phone the lines are also a list. The save button leads the footer. |
| Changing a page | Say it, then old against new with Keep and Drop, the page drawn as it would be. |
| What they want | Asked for and nice to have, each Shown, Close skill or Gap in words with a mark. A close skill says what it is close to, and can be struck. |
| Making | The step it is at, in words: reading the posting, deciding what to argue, writing, someone new to it reading it, rewriting it, checking the changed lines. The page there was stays in view when it is made again. |
| Settings | Subpages: About you, Kinds of role, Skills. |
| Home | Resumes tailored this week; no bar. |

## Transactions

The approved design is `design/prototypes/transactions/`, with the changes below; `design/prototypes/balances/` for Overview, Balances, Analysis and the list. Four places, remembered while away, each answering one question:

| Place | Question | Covers |
|---|---|---|
| Overview | How did this month go? | One month |
| Transactions | What exactly was paid? | Any dates |
| Balances | What did I have and owe on this day? | One day, no charts |
| Analysis | What is changing over time? | 3 months or more. Its last part is Every month |

| Part | Rules |
|---|---|
| Header | The places beside the title, then settings, Add and search. The four keep to one row, which scrolls where words are too large for it, the one shown in sight, also when the words or the row change size; only the row moves. On a phone the places sit under the title, and the button above the tabs reads Add, round here to cover less. On a phone on its side, title, places and buttons make one low line. |
| Waiting | One row however many statements are stopped, above every place. One says what it is, with its own button. Several say how many need the user and what they are, with "Go through them": the dialog opens on the first and steps to the next as each is settled. On Overview the row and the names to place share a card, a hairline between. |
| Being added | What is being sent and read, in words. One file that failed is a row with its reason and Dismiss; more are one row with the count, and each is in a dialog. |
| Stops | A password stays in its dialog while it is tried ("Opening…"), and a wrong one keeps the box focused. Return submits it. An account can only be said to be one of its own kind. |
| Names to place | One slim strip at the top of Overview: overlapped faces, how many and how much, and a button to the cards. Gone when everyone is placed. |
| Cards of names | One name at a time: its total, its newest payments, six categories and Something else, Skip. |
| Chart | Twelve months, a column each and a colour a category, what was usual as a dashed line, the month shown in full strength, a month partly in hatched. Arrows step a year. Pressing a column opens its month. Where it is wider than its room it scrolls with its labels, opening on whole columns. The chosen month's amount stays whole at both edges, moved in from the edge as far as that takes. The smallest part is 3px; "partly in" wraps under its month. |
| Beside the chart | Money in, Net balance at the end of the month shown (pressing it opens Balances on that day; a month not all known is said to be incomplete; gone where nothing is known), then each category that does not count as spent, each a compact tile with its twelve months. Under the chart where there is no room. |
| Tooltip | One for all charts (`lib/tip.ts`): a mouse over a mark, the keyboard on it, or a finger touching it. It stays when focusing scrolls the page, and Escape closes it alone. A row with no colour has no swatch. It says nothing the mark's own label does not. |
| List | By day. Two or more small payments of a day are one row with their faces and total, which opens in place. Ticked rows get a bar with Category. An instalment says "Instalment 3 of 3" before its account. A card payment partly awaited says "₹13,946 waiting for a card statement" there, grey, as nothing is wrong; that line wraps rather than cuts. |
| A month’s sum | The list of one whole month, with nothing else filtered or searched, counts what is out as it is made up, where that is more than was spent: "₹1,10,466 spent, ₹89,150 loans and investments", naming only what is there. From the engine's figures for that month, and only where they come to the list's sum. |
| Dates | The Month filter also takes From and To, either alone: the chip then says "1 Oct to 10 Nov", "From 1 Oct" or "Up to 30 Nov", and its cross goes back to the month on Overview. One day in both says it once. A date field, here, in Analysis and on Balances, is never narrower than its words, and shares its line only where each has that. |
| Days refused | A day before 2000, after 2100 or not real is refused where it is typed, with why. A date field applies on Enter, on leaving it or on a pick, never part way through typing; Balances puts back what it cannot take. A remembered view the engine would refuse falls back to its place's default. Escape in one puts it back as it was and stays; only a second does what it does elsewhere. |
| A day's balance | A list by day closes each day with a chip of its own. One bank account or loan says Balance or Owed; all accounts say Net balance, at the end of the day, since banks print no time and payments of two banks have no order. Only where nothing but the month or dates narrows the list. What moved that day says out or in. A card that shares its bill has none, and the count line says why. The chip goes onto two lines before anything is cut. |
| Balances | Opens on the last day of the month on Overview (today while that month runs): a date field, arrows to month ends, Today. Net balance and one sentence of what it is made of, which ends with the earliest day a bank's statements go up to where one is old: "From statements up to 28 December." The heading says incomplete only where a bank's amount is not known at all, named in plain grey below. Then Bank accounts, Cards, not in net (a shared bill is one row naming its cards, which asks which to list; a card with no amount known is named in a quiet line under them), Loans, not in net, and older accounts in one quiet row with a dialog. A row not covered up to the day shows its last known amount with "as of 28 Dec" in its grey line. A row opens that account's list up to the day. Not on the saved copy: said so, never another day's figures. |
| Balance words | A balance is of a day, never of now. Never "current balance" or "net worth". An amount older than the day or period shown says so quietly, in grey ("as of 28 Dec"), with no warning colour or sign. |
| Period | One control for days (`Period.svelte`): kinds, a label between arrows, From and To, each where wanted. On a phone the kinds are one button. |
| Analysis | One sheet read downwards: four figures (Money in, Spent, Loans, Left over) each with its change from the period before, a sentence on what was set aside and what stayed, one chart, Balance of each account, Categories and Paid the most; then Every month. Balance of each account is there on both sides of the chart: Net balance first and stronger, banks, then Cards, Loans and Older accounts, each group not in net, a row each with a small line, the amount at the end, the change since the first known one, and "as of 28 Nov" where the amount is older than the day all are of, which the heading says once. Card and loan lines are grey: more debt is never coloured as good. Pressing a row draws it in the chart and rings the row; the chart's menu does the same. On a phone a row is two lines. Opens on the last six open months. The period, the chart's side and its account are remembered. While another period is read the last one stays; on the saved copy it is said that it is not there. |
| Line charts | One component (`LineChart.svelte`), its geometry in `chart-line.ts`. In and out: two lines, the ground between them told apart where more went out, what was left over under each month. Balance: Net balance or one account, with a line for nothing wherever anything is below it. A line breaks where nothing is known and is dashed where a month is only partly looked at or an amount is incomplete. Words thin out rather than run into each other. A point of Net balance also lists what each bank held that day. |
| Reading a chart | A mouse, the arrow keys with Home and End, or a finger drawn sideways, up and down still scrolling. A screen reader has it as a slider whose value is the point in words. A mouse press or Enter opens the month on Overview or the day in Balances; a finger has a button under the chart for that. |
| Chart words | Under each month what was left over, in one straight row or not at all. A year is said wherever more than one is shown. A value is labelled once. Every drawing sets its own size and strokes, as a bare `svg` is an icon's. |
| Columns below nothing | A small column below nothing hangs hollow from a line for it, and says "below zero". |
| Categories over time | A small line each, all starting and ending at the same place. A category or payee opens the list with From and To set to the period; Back returns to where Analysis was. |
| Ticking | With a mouse a row's box shows on hover and focus. On touch there are none until Select, by the filters: then rows tick when pressed, and the bar has the count, total, Category and Done. |
| Narrow rows | The category chip is its icon alone, and still opens the menu. Where that would only repeat the face's icon, the name goes in the second line instead. |
| Detail | Beside the list where there is room (660px of content), else in a dialog or sheet. Full value with paise. Where the statement printed it, "Harbour Bank after this payment", or "Northway Loan, owed after this payment". Then "Net balance, end of 5 December", with a small grey "incomplete" where a bank is behind, and no line where nothing is known. A card has only that line. A purchase on instalments lists, under "Bought on instalments", the purchase where known and each instalment, the one shown marked and no link. A payment of card bills lists "Cards paid", each card and its amount, then what still waits; it says it counts nowhere, as does the card's side. A line pressed there brings its row into view, with the keyboard where Enter pressed it. |
| Category | A menu under what was pressed, a sheet on a phone. A single payment of someone paid before asks: all payments to them, or only this one. |
| Two greys | Other and Not sorted share a grey name: Not sorted is drawn lighter, in chart, legend and pills; its signs stay in the text's grey. Home draws a repeated colour lighter and gives amounts named by colour a line each. |
| Amounts | Rupees in Indian grouping. Paise only where there are some, and always in a detail. |
| Colours | A category's colour and icon are names the engine keeps: `--cat-*` in the tokens, mapped in one file. Words say what colour does. |
| Settings | The reader's state with Try again, then subpages: Statements from Mail, Accounts, Statements, Saved passwords, Categories. |
| From Mail | While off, only the switch and what Mail hands over, in the engine's words. On, top to bottom: how it stands, "Approved senders (n)", "To decide (n)" with "Turned off" and "Only links, no files" folded under it, and "Find new senders", which says it searches all the mail, takes minutes and fetches no statements. Idle it stands as "Last checked today 15:37 · took 2 min 30 s · 1 new statement"; before the first check, "No senders approved yet"; checking, "Checking sender 7 of 16". A search is said only under the "Find new senders" row: "Searching your mail for new senders", then, after a full one, "Last searched today 16:54 · 2 new senders" ("ran out of time" where it did). Each may go on during the other, and puts off only its own button. Under way, the time counts up, never down. Trouble and held files are said at the top, with "Check now". |
| Sender | Two lines and a switch. The address leads and no name stands larger: the address is what is approved. Under it "Last statement 1 Jan · All time". The row opens a window (a sheet on a phone) with the name, the latest subject, how many mails and when, what has no file, and "How far back" as chips, stepping through its group. Turning one on with the switch asks "How far back?", 12 months first. One found by itself since the senders were looked for is listed first and says "New" until it is turned on or off. |
| Senders found | One quiet line on Overview while more wait to be decided than have been seen. Opening Statements from Mail or dismissing the line counts as seeing them; one found later brings it back. The empty screen offers Mail beside adding files, or says why Mail cannot give. |
| Not saved | A note or a payee's new name that never reached the Mac stays, marked "Not saved", with Save and Discard, also when opened again. Where the Mac has something newer it is quoted, and only Save replaces it. |
| Search | Of every month: the month is said, not chosen, while it lasts. |
| Back | Returns to where a press led from, as a category to Overview or an account to Balances, scrolled where it was, the keyboard on what was pressed; then leaves selecting; then an item opened inside another, as a payment from a payee. Choosing a place by its segment forgets the way. |
| Waiting for rows | Once another month, account or filter is chosen, the old rows stay where they are, dimmed (after a moment, so a quick answer changes nothing), marked busy and not to be pressed. |
| Long lists | The next page is read as the end comes near; "Show more" stays for where that cannot be told. |
| Choosing | On a phone one of a few is a sheet, never the system's list. |
| Small charts’ names | Under a payment’s or a payee’s twelve columns, whole names where each has a gap to the next, else first letters. Measured, never reckoned in em. |
| Large text | Android draws words larger than CSS reckons, so nothing is decided in em. A figure is measured and shrinks before it loses a digit; a tile puts its columns under a figure that needs the width. From 1.5 times, as measured, rows, categories, picks, balances and settings rows stack and faces go; stacked categories are told apart by a line. A tooltip is no wider than its room, an amount going under its name. A tile is never less high than what it holds. |
| Home | The latest open month's spending against usual, with a bar in its categories' own colours. A phone's small card shows the bar, and the sentence where it is wide enough. |

## Layouts

| | Desktop, over 1100 | iPad, 700 to 1100 | Phone, under 700 or a phone on its side |
|---|---|---|---|
| Navigation | Sidebar 200 to 340, or a 64px rail | Sidebar starting at 200 | Bottom tabs, always ending in More |
| Home | Waiting and lists beside a 300px figures panel | Figures across, under waiting | One column, mini figures |
| Item | Centred dialog, 760px | Same | Bottom sheet as tall as its content |
| Settings | Two panes, 900 by 680 | Same | Full screen, pages and subpages push |
| Toasts | Bottom centre of the content, inside an open item or settings | Same | Above the tabs, or in the sheet |

### A phone on its side

A phone is one however it is held: a finger is its pointer and the short side of its screen is under 600 (`shell/layout.ts`, the one place that decides; never the platform's name). A tablet, an iPad and a small window on a computer go by width. On its side, a phone as above, with what stays kept low:

- Title, places and buttons make one line under Search and Back, which stay on top. The header is as tall as that line, also when nothing is waiting.
- The tabs are one row, each icon beside its label.
- Sheets take the whole height under a slimmer handle; what a footer says stands beside its buttons. With the keyboard up the handle goes too.
- Turning the phone keeps the place, what is open, what is typed and how far down the page is.

### Settings

Five pages, then one for each module, marked "Off" while it is off. Each setting appears once.

| Page | Holds |
|---|---|
| General | Menu bar icon and Open at login (under the Mac's name on a companion), Version, Shortcuts (a subpage, not on touch) |
| Appearance | Theme, Text size, Landscape light, Home figures |
| AI | Found tools, connections, AI for each module, a Usage row |
| Devices | The Mac, whether it is ready and what it lacks, paired devices, Add a device, Browser access |
| Data | Data folder, Remove data for each module |
| *Modules* | The module's switch, what it needs if it needs anything, "Set up AI" when that is what it waits for, then its settings |

In a row with its control beside it, "Saved" appears to the left of the control, so every control ends at the same edge; a tall row says it at its top right. Four choices that do not fit in one row, as Text size at Extra large on a narrow phone, go two by two.

With no engine there are only General, Appearance and Devices. "Choose modules" on Home opens the first module's page, or the list on a phone.

A long page leads to subpages by summary rows: name, one line on what is inside, chevron, one button. What needs attention there (a conflict, a gap, signed out) is said in that line, so no subpage hides it. A subpage has its name in the header with a back arrow, not said again on the page itself (the heading stays for screen readers), and the list keeps its page current. Back goes from subpage to page to list, focus returning to the row that was left; on the Mac, Escape still closes Settings. Search opens the subpage that holds what was searched for.

These pages and subpages replace the settings pages of `talaria.html`.

### AI usage

Settings, AI, Usage, read downwards. Cost here means what the tokens come to at the service's prices, whether Talaria or the service said it.

| Part | Rules |
|---|---|
| Period | This month or All time. |
| Total | The cost large, then tokens in and out with the number of requests, then one quiet line of what applies: how much Talaria worked out, how many have no known cost, how many failed. One short line says costs are at the services' prices per token, plan or not; another names the models some of whose requests have no known price. |
| Chart | A column a day, stacked by module in the usage series colours (`--use-1` to `--use-4`, one a module by its place, `--use-own` for Talaria's own), with a text legend and a Cost / Tokens switch. Empty days are there. All time goes by month past 31 days. Above it are said the greatest column's amount and its day or month, and the month or months drawn, so that they stay in sight when it has slid. Once columns do not all fit, they share the room as whole ones and sliding rests on whole columns, the newest in sight first. A day with any use shows at least 2px of bar, stone-outline grey where no amount is known. Each column says itself in words; one tab stop, arrows with Home and End; the charts' tooltip. Columns that do not fit slide, newest in sight; on touch and on a phone each is 44px wide. |
| Breakdown | By use, model or connection, dearest first, those of unknown cost after by tokens. Each row is its name and cost on one line with the chevron, a thin quiet bar of its share, then tokens and the share in figures ("under 1%", never 0%), and opens to the rest, how many requests first. What a service did not report reads "Not reported", never 0. |
| A module's own | A module may add a group about its share, such as Auto Apply's Applications: figures with the label left and the amount right. All time says it is part of the total; This month says each application counts in full, with what it cost in earlier months. It leads to the list sorted by cost. Nothing where the module is off, has nothing to say or cannot be asked. |
| Recent requests | A row each; "worked out" follows a cost Talaria worked out. |

Header band: at least 92px on Home and 60px on a module (on the phone, as tall as its words), 36% of the height when nothing is waiting. The hills stay under the words and melt into the page.

## The phone

The Talaria look with the behaviour of a native app. Phone rules hang on the layout (`app.mode === 'phone'`, `body.is-phone`; `body.is-side` for a phone on its side), never on the platform.

- **Cards.** Every group of rows sits in its own card: put the rows in `<div class="list">`, with the heading (`.sh`) outside and above it. Off the phone `.list` has no look of its own, so one markup serves every device. Rows are 66px, 12px from the screen's edge, with hairlines between.
- **Sheets.** Items and menus, a module's own among them, come up from the bottom through `Dialog`, which brings the handle and the gestures, and fades content out under the header. A notice that comes or goes leaves what is being read where it is. Pull down from anywhere to close, from the content only when it is at its top. A flick closes; less than a third springs back.
- **Pages.** Swipe an item sideways for the next or previous one. The arrows are there for screen readers only.
- **New** is a button above the tabs. On a module it opens that module's first form.
- **Search** fills the screen and starts with what is waiting. Settings and its pages slide in from the right, with a back arrow and no Done.
- **Touch feedback you can feel** (`haptic` in `host.ts`): a tick when a sheet passes its closing point or a page turns, a firmer one when an action is done.

## Platforms

- Mac only: room for the traffic lights, key hints, the `[` shortcut. Menu bar icon and open at login are the Mac's, so a connected device shows them under the Mac's name.
- Browser: as the layout for its width, with no shortcuts of the Mac's.
- Android: edge to edge with safe-area insets; sheets and fields stay above the keyboard; Back closes the top layer, then goes Home, then leaves; no long-press selection, tap highlight or pull to refresh.

## Companions, devices and Activity

The screens of `design/prototypes/devices/`. What differs by device follows the device the interface is on, never the engine's platform.

| Screen | Rules |
|---|---|
| Connect to your Mac | Replaces Home; no module tabs. Phone: four numbered steps, Scan the code, Type it instead. Browser: the 8-digit code only. What went wrong is said beside the field. |
| Settings, Devices | The Mac first, with whether it is ready and what it lacks, then a row per device with Remove. Then Add a device and Browser access. Not connected: this device, and Connect. |
| Add a device | A dialog. Android phone or iPad and browser. QR code dark on white in both themes, then address, code and time left. It closes itself with a toast and Undo. A code that ran out offers New code; Tailscale problems say what to do. |
| Not answering | A banner: what age the screen is, Try again, Why?. Everything that changes something is off, this device's theme excepted. A saved copy never clears it. On the Mac itself the engine wording stays. |
| Slow to answer | A phone opens on its saved copy with changes off and nothing said. After 1.5 s a banner in the same place says "Checking with your Mac.", the age of what is shown and that changes are off, and controls give that reason. It turns into the one above if the Mac is away, and goes when it answers. |
| Not read yet | A module still being read after the first screen keeps its header where it will be, above the loading rows: never an empty state or an error. A press still answers at once: its item or form opens saying "Reading", and closing it or going elsewhere cancels it. Search says "Still reading." under what it has found. |
| Another version | The module keeps its saved copy, read only, under a banner naming which side to update. A differing core shows only that message. |
| Activity | Home shows the newest five and Show all. The page is off the sidebar and tabs, with Back beside its title: search, module and device filters, rows grouped by day, Load more. State comes first in the row's line, in words; the device is named only when it was not the Mac. New entries do not move what is being read. |

## Writing

- Plain, short, sentence case. Buttons say what they do: "Approve and send", "File as Eating out".
- Toasts say what happened, in the past tense. Errors say what went wrong and what to do.
- Say what is not available; never offer a control that does nothing.
- Use the words in `GLOSSARY.md`.
