// Generated from Rust by `make bindings`. Do not edit by hand.

export type ApplyAddInput = {
	links: string,
	review: boolean,
	tailor: boolean,
	resume: string | null,
	start: boolean,
};

export type ApplyAnswer = {
	id: string,
	question: string,
	value: string,
	basis: ApplyBasis,
	reason: string | null,
	page: number,
	consent: boolean,
};

export type ApplyAnswerInput = {
	answers: ApplyGiven[],
};

export type ApplyAsks = "apply_again";

export type ApplyAttempt = {
	number: number,
	at: string,
	seconds: number,
	usd: number | null,
	state: ApplyState,
	stop: ApplyStop | null,
	line: string,
	byUser: boolean,
	pages: ApplyPage[],
};

export type ApplyBasis = "stated" | "worked_out" | "supported" | "default" | "you";

export type ApplyBusy = {
	what: ApplyBusyWith,
	seconds: number,
};

export type ApplyBusyWith = "thinking" | "page" | "mail" | "reading" | "resume";

export type ApplyChangeInput = {
	id: string,
	review: boolean,
	tailor: boolean,
	resume: string | null,
};

export type ApplyCheckInput = {
	text: string,
};

export type ApplyChecked = {
	lines: ApplyLine[],
};

export type ApplyChoice = {
	value: string,
	count: number,
};

export type ApplyChoices = {
	choices: ApplyChoice[],
};

export type ApplyChoicesInput = {
	column: ApplyColumn,
	list: ApplyListInput,
};

export type ApplyColumn = "job" | "state" | "line" | "added" | "updated" | "applied" | "place" | "pay" | "experience" | "fit" | "attempts" | "site" | "time" | "cost";

export type ApplyColumnFilter = {
	column: ApplyColumn,
	values?: string[],
	from?: string | null,
	to?: string | null,
	text?: string | null,
};

export type ApplyCompanyInput = {
	id: string,
	company: string,
};

export type ApplyConflict = {
	name: string,
	values: string[],
};

export type ApplyCost = {
	on: ApplyCostOn,
	usd: number | null,
	again: number | null,
};

export type ApplyCostOn = "reading" | "resume" | "filling" | "messages" | "unsplit";

export type ApplyCosts = {
	sent: number,
	sentUsd: number | null,
	unsent: number,
	unsentUsd: number | null,
};

export type ApplyCostsInput = {
	period: ApplyCostsPeriod,
};

export type ApplyCostsPeriod = "month" | "all";

export type ApplyDay = {
	date: string,
	count: number,
};

export type ApplyDoing = {
	at: string,
	seconds: number,
	text: string,
	kind: ApplyDoingKind,
	given: ApplyGave[],
};

export type ApplyDoingKind = "words" | "read" | "filled" | "uploaded" | "clicked" | "sent" | "signed_in" | "mail" | "trouble";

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

export type ApplyFit = {
	met: number,
	of: number,
};

export type ApplyGave = {
	question: string,
	value: string,
};

export type ApplyGiven = {
	id: string,
	value: string,
	scope: ApplyScope,
};

export type ApplyGroup = {
	id: string,
	count: number,
};

export type ApplyGroupBy = "stage" | "date" | "none";

export type ApplyHeard = "received" | "asks" | "interview" | "offer" | "rejected";

export type ApplyHop = {
	site: string,
	address: string,
};

export type ApplyIdInput = {
	id: string,
};

export type ApplyImportInput = {
	text: string,
};

export type ApplyJob = {
	row: ApplyRow,
	costs: ApplyCost[],
	link: string,
	addedAt: string,
	appliedAt: string | null,
	review: boolean,
	resume: string | null,
	resumeWhy: string | null,
	resumeFile: boolean,
	resumeDrawing: boolean,
	rule: string | null,
	confirmation: string | null,
	reference: string | null,
	route: ApplyHop[],
	timeline: ApplyMoment[],
	posting: ApplyPosting | null,
	facts: ApplyNoted[],
	watch: ApplyNoted[],
	fit: ApplyNeed[],
	told: ApplyGave[],
	others: number,
	open: ApplyQuestion[],
	rivals: ApplyRow[],
	same: boolean,
	pageOpen: boolean,
	attempts: ApplyAttempt[],
	messages: ApplyMessage[],
	reading: boolean,
	mails: ApplyMail[],
	probable: ApplyProbable | null,
	asking: ApplyMail | null,
	follows: boolean,
};

export type ApplyLimits = {
	maxYears: number | null,
	places: string[],
	remote: boolean,
	graduationYear: number | null,
};

export type ApplyLine = {
	text: string,
	kind: ApplyLineKind,
	job: ApplyRow | null,
};

export type ApplyLineKind = "new" | "here" | "twice" | "not_a_link";

export type ApplyList = {
	today: string,
	stages: ApplyStages,
	week: ApplyWeek,
	now: ApplyNow | null,
	appliedThisWeek: number,
	questions: number,
	paused: boolean,
	held: string | null,
	missing: ApplyMissing[],
	tailoring: boolean,
	matched: number,
	groups: ApplyGroup[],
	rows: ApplyRow[],
	next: string | null,
};

export type ApplyListInput = {
	stage?: ApplyStage | null,
	day?: string | null,
	search?: string | null,
	group?: ApplyGroupBy,
	sort?: ApplySort | null,
	filters?: ApplyColumnFilter[],
	folded?: string[],
	week?: string | null,
	before?: string | null,
};

export type ApplyLive = {
	job: ApplyRow | null,
	seconds: number,
	words: string | null,
	doing: ApplyDoing[],
	page: ApplyPlace | null,
	picture: number,
	clicked: boolean,
	queued: number,
	paused: boolean,
	ended: ApplyRow | null,
	usd: number | null,
	busy: ApplyBusy | null,
	resumeDrawing: boolean,
};

export type ApplyLivePicture = {
	picture: number,
	data: string | null,
};

export type ApplyLogin = {
	id: string,
	site: string,
	company: string | null,
	username: string,
	google: boolean,
};

export type ApplyMail = {
	id: string,
	thread: string,
	mail: string,
	sender: string,
	subject: string,
	at: string,
	sentence: string,
	kind: ApplyHeard | null,
	asks: string | null,
	by: string | null,
};

export type ApplyMailOtherInput = {
	id: string,
	job: string | null,
};

export type ApplyMessage = {
	at: string,
	you: boolean,
	text: string,
	asks: ApplyAsks | null,
};

export type ApplyMissing = "profile" | "resume" | "import" | "browser" | "ai";

export type ApplyMoment = {
	at: string,
	text: string,
};

export type ApplyNeed = {
	need: string,
	how: ApplyNeedMet,
	why: string,
};

export type ApplyNeedMet = "met" | "partly" | "missing";

export type ApplyNoted = {
	name: string,
	value: string,
	quote: string | null,
};

export type ApplyNow = {
	id: string,
	title: string,
	company: string,
	site: string,
	seconds: number,
	line: string,
};

export type ApplyPage = {
	number: number,
	title: string,
	site: string,
	at: string,
	before: boolean,
	after: boolean,
	doing: ApplyDoing[],
	answers: ApplyAnswer[],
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
	after: boolean,
};

export type ApplyPlace = {
	number: number,
	title: string,
	site: string,
};

export type ApplyPosting = {
	site: string,
	summary: string,
	duties: string[],
	must: string[],
	nice: string[],
	skills: string[],
	company: string,
	differences: string[],
	original: string,
};

export type ApplyProbable = {
	mail: ApplyMail,
	why: string,
	others: ApplyRow[],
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

export type ApplyReorderInput = {
	id: string,
	before?: string | null,
	after?: string | null,
	first?: boolean,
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

export type ApplyResumeDrawing = {
	svg: string,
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
	stage: ApplyStage,
	group: string,
	line: string,
	number: string,
	tail: string,
	added: string,
	at: string,
	applied: string | null,
	again: boolean,
	review: boolean,
	tailor: boolean,
	resume: string | null,
	pay: string | null,
	experience: string | null,
	fit: ApplyFit | null,
	attempts: number,
	seconds: number | null,
	usd: number | null,
	heard: ApplyHeard | null,
	quiet: boolean,
	probable: boolean,
};

export type ApplyScope = "profile" | "company" | "job";

export type ApplySort = {
	by: ApplyColumn,
	down: boolean,
};

export type ApplyStage = "ready" | "queued" | "needs_you" | "applied" | "over";

export type ApplyStages = {
	startable: number,
	ready: number,
	queued: number,
	needsYou: number,
	applied: number,
	over: number,
};

export type ApplyStartInput = {
	ids: string[],
};

export type ApplyState = "ready" | "queued" | "running" | "applied" | "stopped";

export type ApplyStop = "questions" | "review" | "captcha" | "code" | "unclear" | "stuck" | "pick" | "trouble" | "closed" | "not_eligible" | "company_limit" | "already_applied" | "not_applying" | "no_way";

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

export type ApplyWeek = {
	days: ApplyDay[],
	earlier: boolean,
	later: boolean,
};

/** `module_query` names, inputs and results. */
export type ApplyQueries = {
	list: { input: ApplyListInput; result: ApplyList };
	choices: { input: ApplyChoicesInput; result: ApplyChoices };
	check: { input: ApplyCheckInput; result: ApplyChecked };
	job: { input: ApplyIdInput; result: ApplyJob };
	live: { input: null; result: ApplyLive };
	costs: { input: ApplyCostsInput; result: ApplyCosts };
	live_picture: { input: null; result: ApplyLivePicture };
	resume_drawing: { input: ApplyIdInput; result: ApplyResumeDrawing };
	questions: { input: null; result: ApplyQuestions };
	picture: { input: ApplyPictureInput; result: ApplyPicture };
	profile: { input: null; result: ApplyProfile };
};

/** `module_act` names and inputs. Each returns an `Outcome`. */
export type ApplyActs = {
	add: { input: ApplyAddInput };
	start: { input: ApplyStartInput };
	reorder: { input: ApplyReorderInput };
	change: { input: ApplyChangeInput };
	stop: { input: ApplyIdInput };
	company_save: { input: ApplyCompanyInput };
	answer: { input: ApplyAnswerInput };
	tell: { input: ApplyTellInput };
	try_again: { input: ApplyIdInput };
	apply_anyway: { input: ApplyIdInput };
	send: { input: ApplyIdInput };
	mark_applied: { input: ApplyIdInput };
	not_applying: { input: ApplyIdInput };
	mail_yes: { input: ApplyIdInput };
	mail_other: { input: ApplyMailOtherInput };
	mail_done: { input: ApplyIdInput };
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

export const CONTRACT = "e537481af39f";
