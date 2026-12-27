// Generated from Rust by `make bindings`. Do not edit by hand.

export type ResumeAbout = {
	name: string,
	title: string,
	place: string,
	email: string,
	phone: string,
	links: string[],
};

export type ResumeBox = {
	line: string,
	x: number | null,
	y: number | null,
	w: number | null,
	h: number | null,
};

export type ResumeChange = {
	asked: string,
	working: boolean,
	failed: string | null,
	note: string | null,
	lines: ResumeChanged[],
};

export type ResumeChanged = {
	was: string,
	now: string,
};

export type ResumeDrawing = {
	svg: string,
	width: number | null,
	height: number | null,
	boxes: ResumeBox[],
};

export type ResumeEntry = {
	id: string,
	kind: ResumeEntryKind,
	name: string,
	role: string,
	place: string,
	start: string | null,
	end: string | null,
	current: boolean,
	dates: string,
	link: string,
	repo: string | null,
	repoRead: string | null,
	reading: boolean,
	trouble: string | null,
	highlights: ResumeHighlight[],
};

export type ResumeEntryInput = {
	id: string | null,
	kind: ResumeEntryKind,
	name: string,
	role: string,
	place: string,
	start: string | null,
	end: string | null,
	current: boolean,
	link: string,
	repo: string | null,
};

export type ResumeEntryKind = "job" | "research" | "project" | "education" | "position" | "achievement";

export type ResumeEntryRow = {
	id: string,
	kind: ResumeEntryKind,
	name: string,
	role: string,
	dates: string,
	highlights: number,
	open: number,
	fresh: boolean,
};

export type ResumeEstimate = {
	text: string,
	working: string,
	accepted: boolean,
};

export type ResumeEstimateInput = {
	id: string,
	text: string,
};

export type ResumeFile = {
	name: string,
	data: string,
};

export type ResumeGap = {
	id: string,
	name: string,
	question: string,
	jobs: number,
	of: number,
};

export type ResumeGivenFile = {
	name: string,
	data: string,
};

export type ResumeHighlight = {
	id: string,
	entry: string,
	title: string,
	before: string,
	did: string,
	with: string[],
	result: string,
	details: string[],
	readsAs: string,
	question: string | null,
	estimate: ResumeEstimate | null,
	mark: ResumeMark,
	suggestion: string | null,
	strong: boolean,
};

export type ResumeHighlightInput = {
	id: string | null,
	entry: string,
	title: string,
	before: string,
	did: string,
	with: string[],
	result: string,
	details: string[],
};

export type ResumeIdInput = {
	id: string,
};

export type ResumeIdsInput = {
	ids: string[],
};

export type ResumeKind = {
	id: string,
	name: string,
	about: string,
	page: ResumePageRow | null,
};

export type ResumeKindInput = {
	id: string | null,
	name: string,
	about: string,
};

export type ResumeLine = {
	id: string,
	text: string,
	under: string,
	entry: string | null,
	highlight: string | null,
	editable: boolean,
	pinned: boolean,
};

export type ResumeLineIdInput = {
	id: string,
	line: string,
};

export type ResumeLineInput = {
	id: string,
	line: string,
	text: string,
};

export type ResumeMark = "none" | "new" | "changed" | "suggested" | "outdated";

export type ResumeMet = "shown" | "stretched" | "gap";

export type ResumeOverview = {
	entries: ResumeEntryRow[],
	general: ResumeKind[],
	tailored: ResumePageRow[],
	tailoredThisWeek: number,
	adding: ResumeGap[],
	missing: string | null,
	suggested: number,
	telling: boolean,
};

export type ResumePage = {
	sections: ResumePageSection[],
	spare: ResumeLine[],
	wants: ResumeWant[],
	stretched: ResumeStretched[],
	remarks: string[],
	posting: string | null,
	change: ResumeChange | null,
} & ResumePageRow;

export type ResumePageRow = {
	id: string,
	name: string,
	company: string,
	state: ResumePageState,
	note: string,
	at: string,
	stale: boolean,
	taken: boolean,
};

export type ResumePageSection = {
	title: string,
	lines: ResumeLine[],
};

export type ResumePageState = "making" | "ready" | "failed";

export type ResumeSayInput = {
	id: string,
	text: string,
};

export type ResumeSkill = {
	name: string,
	highlights: number,
	told: boolean,
};

export type ResumeSkillInput = {
	name: string,
};

export type ResumeSkills = {
	skills: ResumeSkill[],
	stretched: ResumeStretched[],
};

export type ResumeStretched = {
	name: string,
	from: string,
	why: string,
	struck: boolean,
};

export type ResumeStrikeInput = {
	name: string,
	struck: boolean,
};

export type ResumeSwapInput = {
	id: string,
	line: string,
	instead: string | null,
};

export type ResumeTailorInput = {
	company: string,
	title: string,
	posting: string,
};

export type ResumeTellInput = {
	text: string,
	entry: string | null,
	highlight: string | null,
	gap: string | null,
	repo: string | null,
	file: ResumeGivenFile | null,
};

export type ResumeTelling = {
	id: string,
	at: string,
	text: string,
	with: string | null,
	state: ResumeTellingState,
	answer: string,
	undoable: boolean,
	entries: string[],
};

export type ResumeTellingState = "working" | "done" | "failed" | "undone";

export type ResumeTellings = {
	tellings: ResumeTelling[],
	next: string | null,
};

export type ResumeTellingsInput = {
	entry: string | null,
	before: string | null,
};

export type ResumeWant = {
	text: string,
	must: boolean,
	met: ResumeMet,
};

/** `module_query` names, inputs and results. */
export type ResumeQueries = {
	overview: { input: null; result: ResumeOverview };
	entry: { input: ResumeIdInput; result: ResumeEntry };
	tellings: { input: ResumeTellingsInput; result: ResumeTellings };
	page: { input: ResumeIdInput; result: ResumePage };
	drawing: { input: ResumeIdInput; result: ResumeDrawing };
	file: { input: ResumeIdInput; result: ResumeFile };
	about: { input: null; result: ResumeAbout };
	skills: { input: null; result: ResumeSkills };
};

/** `module_act` names and inputs. Each returns an `Outcome`. */
export type ResumeActs = {
	tell: { input: ResumeTellInput };
	telling_undo: { input: ResumeIdInput };
	telling_again: { input: ResumeIdInput };
	entry_save: { input: ResumeEntryInput };
	entry_remove: { input: ResumeIdInput };
	entry_update: { input: ResumeIdInput };
	highlight_save: { input: ResumeHighlightInput };
	highlight_remove: { input: ResumeIdInput };
	highlight_seen: { input: ResumeIdsInput };
	suggestion_keep: { input: ResumeIdsInput };
	suggestion_drop: { input: ResumeIdsInput };
	question_skip: { input: ResumeIdInput };
	estimate_accept: { input: ResumeEstimateInput };
	estimate_drop: { input: ResumeIdInput };
	about_save: { input: ResumeAbout };
	skill_save: { input: ResumeSkillInput };
	skill_remove: { input: ResumeSkillInput };
	skill_strike: { input: ResumeStrikeInput };
	kind_save: { input: ResumeKindInput };
	kind_remove: { input: ResumeIdInput };
	make: { input: ResumeIdInput };
	tailor: { input: ResumeTailorInput };
	make_again: { input: ResumeIdInput };
	page_remove: { input: ResumeIdInput };
	page_save: { input: ResumeIdInput };
	line_save: { input: ResumeLineInput };
	line_remove: { input: ResumeLineIdInput };
	line_use: { input: ResumeSwapInput };
	change_say: { input: ResumeSayInput };
	change_keep: { input: ResumeIdInput };
	change_drop: { input: ResumeIdInput };
	gap_dismiss: { input: ResumeIdInput };
};

export const CONTRACT = "4551f3b48e1a";
