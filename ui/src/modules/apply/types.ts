// Generated from Rust by `make bindings`. Do not edit by hand.

export type ApplyAddInput = {
	links: string,
	review: boolean,
	tailor: boolean,
	resume: string | null,
};

export type ApplyAnswer = {
	id: string,
	question: string,
	value: string,
	basis: ApplyBasis,
	reason: string | null,
	page: number,
};

export type ApplyAnswerInput = {
	answers: ApplyGiven[],
};

export type ApplyBasis = "stated" | "worked_out" | "supported" | "default" | "you";

export type ApplyConflict = {
	name: string,
	values: string[],
};

export type ApplyFact = {
	id: string,
	name: string,
	value: string,
	group: string,
	company: string | null,
	wordings: string[],
};

export type ApplyFactInput = {
	id: string | null,
	name: string,
	value: string,
	group: string,
	company: string | null,
};

export type ApplyFilter = "all" | "needs_you" | "queued" | "applied" | "over";

export type ApplyGiven = {
	id: string,
	value: string,
	scope: ApplyScope,
};

export type ApplyIdInput = {
	id: string,
};

export type ApplyImportInput = {
	text: string,
};

export type ApplyJob = {
	row: ApplyRow,
	link: string,
	addedAt: string,
	appliedAt: string | null,
	review: boolean,
	resume: string | null,
	resumeWhy: string | null,
	resumeFile: boolean,
	rule: string | null,
	confirmation: string | null,
	description: string,
	answers: ApplyAnswer[],
	open: ApplyQuestion[],
	consents: string[],
	pages: ApplyPage[],
	steps: ApplyStep[],
	rivals: ApplyRow[],
	pageOpen: boolean,
};

export type ApplyLimits = {
	maxYears: number | null,
	places: string[],
	remote: boolean,
	graduationYear: number | null,
};

export type ApplyList = {
	needsYou: number,
	queued: number,
	running: number,
	applied: number,
	appliedThisWeek: number,
	questions: number,
	paused: boolean,
	held: string | null,
	missing: ApplyMissing[],
	tailoring: boolean,
	rows: ApplyRow[],
	next: string | null,
};

export type ApplyListInput = {
	filter?: ApplyFilter,
	before?: string | null,
};

export type ApplyLogin = {
	id: string,
	site: string,
	company: string | null,
	username: string,
	google: boolean,
};

export type ApplyMissing = "profile" | "resume" | "import" | "browser" | "ai";

export type ApplyPage = {
	number: number,
	title: string,
	site: string,
	at: string,
	picture: boolean,
};

export type ApplyPickInput = {
	company: string,
	keep: string[],
};

export type ApplyPicture = {
	data: string,
};

export type ApplyPictureInput = {
	id: string,
	page: number,
};

export type ApplyProfile = {
	facts: ApplyFact[],
	gaps: string[],
	conflicts: ApplyConflict[],
	waiting: ApplyWaiting | null,
	limits: ApplyLimits,
	resumes: ApplyResume[],
	logins: ApplyLogin[],
	signUp: boolean,
};

export type ApplyQuestion = {
	id: string,
	question: string,
	options: string[],
	many: boolean,
	suggested: string | null,
	scope: ApplyScope,
	now: string | null,
	jobs: ApplyRow[],
};

export type ApplyQuestions = {
	questions: ApplyQuestion[],
};

export type ApplyResume = {
	id: string,
	name: string,
	about: string,
	usual: boolean,
};

export type ApplyResumeAddInput = {
	name: string,
	about: string,
	data: string,
};

export type ApplyResumeInput = {
	id: string,
	name: string,
	about: string,
	usual: boolean,
};

export type ApplyRow = {
	id: string,
	title: string,
	company: string,
	place: string,
	site: string,
	state: ApplyState,
	stop: ApplyStop | null,
	waits: boolean,
	line: string,
	at: string,
};

export type ApplyScope = "profile" | "company" | "job";

export type ApplyState = "queued" | "running" | "applied" | "stopped";

export type ApplyStep = {
	at: string,
	text: string,
	trouble: boolean,
};

export type ApplyStop = "questions" | "review" | "captcha" | "code" | "unclear" | "stuck" | "pick" | "trouble" | "closed" | "not_eligible" | "company_limit" | "already_applied" | "not_applying";

export type ApplyTellInput = {
	id: string,
	text: string,
};

export type ApplyWaiting = {
	facts: ApplyFact[],
	gaps: string[],
	conflicts: ApplyConflict[],
	limits: ApplyLimits,
	logins: number,
	signUp: boolean,
};

/** `module_query` names, inputs and results. */
export type ApplyQueries = {
	list: { input: ApplyListInput; result: ApplyList };
	job: { input: ApplyIdInput; result: ApplyJob };
	questions: { input: null; result: ApplyQuestions };
	picture: { input: ApplyPictureInput; result: ApplyPicture };
	profile: { input: null; result: ApplyProfile };
};

/** `module_act` names and inputs. Each returns an `Outcome`. */
export type ApplyActs = {
	add: { input: ApplyAddInput };
	answer: { input: ApplyAnswerInput };
	tell: { input: ApplyTellInput };
	try_again: { input: ApplyIdInput };
	apply_anyway: { input: ApplyIdInput };
	send: { input: ApplyIdInput };
	mark_applied: { input: ApplyIdInput };
	not_applying: { input: ApplyIdInput };
	remove: { input: ApplyIdInput };
	open_browser: { input: ApplyIdInput };
	resume_open: { input: ApplyIdInput };
	pick: { input: ApplyPickInput };
	pause: { input: null };
	resume: { input: null };
	fact_save: { input: ApplyFactInput };
	fact_remove: { input: ApplyIdInput };
	limits_save: { input: ApplyLimits };
	resume_add: { input: ApplyResumeAddInput };
	resume_save: { input: ApplyResumeInput };
	resume_remove: { input: ApplyIdInput };
	login_remove: { input: ApplyIdInput };
	import: { input: ApplyImportInput };
	import_accept: { input: null };
	import_drop: { input: null };
};

export const CONTRACT = "b1649d63f25d";
