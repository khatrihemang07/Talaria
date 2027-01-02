// Generated from Rust by `make bindings`. Do not edit by hand.

export type MoneyAcceptAccount = {
	id: string,
	name: string,
	kind: MoneyAccountKind,
	same?: string | null,
};

export type MoneyAcceptInput = {
	id: string,
	accounts: MoneyAcceptAccount[],
};

export type MoneyAccountInput = {
	id: string,
	kind?: MoneyPeriodKind | null,
	span?: MoneySpan | null,
};

export type MoneyAccountKind = "bank" | "card" | "loan";

export type MoneyAccountMonth = {
	month: string,
	part: boolean,
	moneyIn: number,
	moneyOut: number,
	ownIn: number,
	ownOut: number,
};

export type MoneyAccountName = {
	id: string,
	name: string,
	kind: MoneyAccountKind,
};

export type MoneyAccountPage = {
	holding: MoneyHolding,
	sharedWith: string[],
	within: MoneyGroupName | null,
	today: string,
	kind: MoneyPeriodKind,
	span: MoneySpan,
	earlier: MoneySpan | null,
	later: MoneySpan | null,
	course: MoneyPoint[],
	months: MoneyAccountMonth[],
	average: MoneyAverage | null,
	categories: MoneyPaidFor[],
	payees: MoneyPaid[],
	repeats: MoneyRepeat[],
	lowest: MoneyLowest[],
	bills: MoneyBill[],
};

export type MoneyAnalysis = {
	kind: MoneyPeriodKind,
	span: MoneySpan,
	earlier: MoneySpan | null,
	later: MoneySpan | null,
	compared: MoneySpan | null,
	comparedTo: string | null,
	pace: MoneyPace | null,
	cover: string | null,
	months: MoneyFlow[],
	total: MoneyFlow,
	change: MoneyChange | null,
	choices: MoneyChoice[],
	balance: MoneyPoint[],
	net: MoneyPoint[],
	accounts: MoneyCourse[],
	categories: MoneyCompared[],
	uncounted: MoneyCompared[],
	trend: string[],
	payees: MoneyPaid[],
	largest: MoneyRow[],
};

export type MoneyAnalysisInput = {
	kind?: MoneyPeriodKind | null,
	span?: MoneySpan | null,
	account?: string | null,
};

export type MoneyAverage = {
	moneyIn: number,
	moneyOut: number,
	ownIn: number,
	ownOut: number,
};

export type MoneyBack = "new" | "three" | "six" | "twelve" | "all";

export type MoneyBalance = {
	accounts: MoneyAccountName[],
	balance: MoneyDayBalance,
	asOf: string | null,
};

export type MoneyBalances = {
	day: string,
	today: string,
	earlier: string | null,
	later: string | null,
	net: number | null,
	estimated: boolean,
	afterCards: MoneyDayBalance | null,
	held: number,
	owed: number,
	behind: string[],
	unknown: string[],
	unknownCards: string[],
	bank: MoneyHolding[],
	cards: MoneyHolding[],
	loans: MoneyHolding[],
	old: MoneyHolding[],
	course: MoneyPoint[],
};

export type MoneyBalancesInput = {
	day?: string | null,
};

export type MoneyBill = {
	day: string,
	cards: string[],
	amount: number,
	paid: number,
	paidOn: string | null,
};

export type MoneyCardPaid = {
	id: string,
	card: string,
	date: string,
	amount: number,
};

export type MoneyCategoriseInput = {
	ids: string[],
	category: string,
	payee: boolean,
};

export type MoneyCategory = {
	id: string,
	name: string,
	colour: MoneyColour,
	icon: MoneyIcon,
	counts: boolean,
	parent: string | null,
};

export type MoneyCategoryInput = {
	id: string,
	new: boolean,
	name: string,
	colour: MoneyColour,
	icon: MoneyIcon,
	counts: boolean,
	parent?: string | null,
};

export type MoneyCategoryRemoveInput = {
	id: string,
	to: string,
};

export type MoneyCategoryUse = {
	category: MoneyCategory,
	payees: number,
	transactions: number,
};

export type MoneyChange = {
	moneyIn: number,
	spent: number,
	left: number,
};

export type MoneyCheck = {
	name: string,
	printed: number | null,
	read: number | null,
	text: string,
};

export type MoneyChoice = {
	id: string,
	name: string,
	kind: MoneyAccountKind,
};

export type MoneyColour = "blue" | "orange" | "violet" | "green" | "pink" | "gold" | "teal" | "red" | "indigo" | "grey" | "cyan" | "brown" | "lime" | "slate";

export type MoneyColumn = {
	month: string,
	amount: number,
	state: MoneyMonthState,
};

export type MoneyCompared = {
	category: string,
	subcategories: MoneyCompared[],
	amount: number,
	payments: number,
	change: number | null,
	months: number[],
	payees: MoneyPaid[],
};

export type MoneyCourse = {
	id: string,
	name: string,
	kind: MoneyAccountKind,
	asOf: string | null,
	amounts: (number | null)[],
	estimated: boolean[],
};

export type MoneyDay = {
	date: string,
	out: number,
	moneyIn: number,
	balance: MoneyDayBalance | null,
	net: MoneyPoint | null,
	rows: MoneyRow[],
};

export type MoneyDayBalance = {
	amount: number,
	owed: boolean,
	workedOut: boolean,
};

export type MoneyDirection = "out" | "in";

export type MoneyDot = "seen" | "missed" | "unknown" | "before";

export type MoneyFace = {
	id: string | null,
	name: string,
	kind: MoneyKind,
};

export type MoneyFailed = {
	id: string,
	file: string,
	reason: string,
};

export type MoneyFileInput = {
	upload: string,
	name: string,
	part: number,
	parts: number,
	data: string,
};

export type MoneyFlow = {
	month: string | null,
	state: MoneyMonthState,
	moneyIn: number,
	spent: number,
	left: number,
	parts: MoneyPart[],
};

export type MoneyGroupName = {
	id: string,
	name: string,
	kind: MoneyAccountKind,
	accounts: string[],
};

export type MoneyGuessing = {
	on: boolean,
	asking: boolean,
	trouble: string | null,
};

export type MoneyHolding = {
	id: string,
	name: string,
	kind: MoneyAccountKind,
	group: boolean,
	accounts: MoneyMember[],
	older: MoneyMember[],
	lines: MoneyBalance[],
	balance: MoneyDayBalance | null,
	asOf: string | null,
	course: (number | null)[],
};

export type MoneyHoldings = {
	reader: MoneyReader,
	statements: MoneyStatement[],
	passwords: MoneySavedPassword[],
	categories: MoneyCategoryUse[],
};

export type MoneyIcon = "house" | "heart" | "people" | "basket" | "bag" | "fork" | "train" | "bank" | "rising" | "dots" | "question" | "pill" | "book" | "ticket" | "gift" | "phone" | "paw" | "tools" | "plane" | "shield";

export type MoneyIdInput = {
	id: string,
};

export type MoneyInstalment = {
	number: number,
	of: number,
};

export type MoneyKind = "person" | "shop" | "bank";

export type MoneyList = {
	count: number,
	out: number,
	moneyIn: number,
	days: MoneyDay[],
	next: string | null,
	prev: string | null,
	months: MoneyListMonth[],
};

export type MoneyListInput = {
	from?: string | null,
	to?: string | null,
	category?: string | null,
	account?: string | null,
	direction?: MoneyDirection | null,
	payee?: string | null,
	search?: string | null,
	after?: string | null,
	before?: string | null,
};

export type MoneyListMonth = {
	month: string,
	count: number,
	spent: number,
	moneyIn: number,
};

export type MoneyLowest = {
	month: string,
	day: string,
	amount: number,
	estimated: boolean,
};

export type MoneyMail = {
	allowed: boolean,
	trouble: string | null,
	checking: boolean,
	run: MoneyMailRun | null,
	last: MoneyMailLast | null,
	checked: string | null,
	search: MoneyMailSearch | null,
	searched: MoneyMailSearched | null,
	senders: MoneySender[],
};

export type MoneyMailLast = {
	seconds: number,
	statements: number,
};

export type MoneyMailRun = {
	at: number,
	of: number,
	started: string,
	seconds: number,
};

export type MoneyMailSearch = {
	whole: boolean,
	started: string,
	seconds: number,
};

export type MoneyMailSearched = {
	at: string,
	found: number,
	late: boolean,
};

export type MoneyMember = {
	id: string,
	name: string,
	kind: MoneyAccountKind,
	ending: string | null,
	from: string | null,
	to: string | null,
	gap: string | null,
};

export type MoneyMonthState = "open" | "partly" | "none";

export type MoneyMonthly = {
	month: string | null,
	total: number,
	seen: number,
	of: number,
	months: string[],
	groups: MoneyMonthlyGroup[],
};

export type MoneyMonthlyGroup = {
	name: string,
	total: number,
	rows: MoneyMonthlyRow[],
};

export type MoneyMonthlyRow = {
	face: MoneyFace,
	category: string | null,
	amount: number,
	day: string,
	note: string | null,
	dots: MoneyDot[],
};

export type MoneyNewAccount = {
	id: string,
	name: string,
	kind: MoneyAccountKind,
	ending: string | null,
	app: string | null,
};

export type MoneyNoteInput = {
	id: string,
	text: string,
};

export type MoneyOverview = {
	reader: MoneyReader,
	fromMail: boolean,
	newSenders: number,
	empty: boolean,
	reading: MoneyReading,
	stops: MoneyStopRow[],
	categories: MoneyCategory[],
	accounts: MoneyAccountName[],
	groups: MoneyGroupName[],
	who: MoneyWhoStrip,
	used: MoneyUsed,
	guessing: MoneyGuessing,
};

export type MoneyPace = {
	month: string,
	to: string | null,
	spent: number[],
	usual: number[],
	change: number | null,
	sentence: string,
};

export type MoneyPaid = {
	face: MoneyFace,
	category: string | null,
	amount: number,
	payments: number,
};

export type MoneyPaidFor = {
	category: string | null,
	amount: number,
	payments: number,
	subcategories: MoneyPaidFor[],
};

export type MoneyPart = {
	category: string,
	amount: number,
};

export type MoneyPasswordInput = {
	id: string,
	password: string,
	keep: boolean,
};

export type MoneyPasswordSaveInput = {
	name: string,
	password: string,
};

export type MoneyPayee = {
	face: MoneyFace,
	was: string | null,
	category: string | null,
	placed: boolean,
	guessed: boolean,
	paid: number,
	received: number,
	payments: number,
	entries: number,
	monthly: string | null,
	columns: MoneyColumn[],
	latest: MoneyRow[],
};

export type MoneyPeriodKind = "this_month" | "last_month" | "three" | "six" | "twelve" | "all" | "custom";

export type MoneyPlaceInput = {
	id: string,
	category: string,
};

export type MoneyPlan = {
	purchase: MoneyRow | null,
	instalments: MoneyRow[],
};

export type MoneyPoint = {
	day: string,
	amount: number | null,
	incomplete: boolean,
	estimated: boolean,
	afterCards: MoneyDayBalance | null,
};

export type MoneyPrinted = {
	from: string,
	text: string,
};

export type MoneyReader = {
	state: MoneyReaderState,
	reason: string | null,
};

export type MoneyReaderState = "ready" | "setting_up" | "failed";

export type MoneyReading = {
	now: string | null,
	waiting: number,
	done: number,
	failed: MoneyFailed[],
};

export type MoneyRenameInput = {
	id: string,
	name: string,
};

export type MoneyRepeat = {
	face: MoneyFace,
	category: string | null,
	amount: number,
	incoming: boolean,
	day: string,
	seen: boolean,
};

export type MoneyRow = {
	id: string,
	date: string,
	face: MoneyFace,
	way: MoneyWay,
	amount: number,
	category: string | null,
	guessed: boolean,
	account: string,
	accountId: string,
	balance: MoneyDayBalance | null,
	small: boolean,
	monthly: boolean,
	note: boolean,
	instalment: MoneyInstalment | null,
	waiting: number | null,
};

export type MoneySavedPassword = {
	id: string,
	name: string,
	opened: string | null,
};

export type MoneySender = {
	address: string,
	name: string,
	state: MoneySenderState,
	arrived: boolean,
	back: MoneyBack,
	mails: number,
	from: string | null,
	to: string | null,
	subject: string,
	latest: string | null,
	withoutFile: number,
	fetched: number,
	left: number,
};

export type MoneySenderInput = {
	address: string,
	on: boolean,
	back: MoneyBack,
};

export type MoneySenderState = "new" | "on" | "off";

export type MoneySpan = {
	from: string,
	to: string,
};

export type MoneyStatement = {
	id: string,
	file: string,
	about: string,
	from: string | null,
	to: string | null,
	transactions: number,
	added: number,
	on: string,
};

export type MoneyStop = {
	row: MoneyStopRow,
	wrong: boolean,
	trying: boolean,
	accounts: MoneyNewAccount[],
	checks: MoneyCheck[],
	transactions: number,
	sample: MoneyStopLine[],
};

export type MoneyStopKind = "password" | "account" | "figures";

export type MoneyStopLine = {
	date: string,
	text: string,
	amount: number,
	out: boolean,
};

export type MoneyStopRow = {
	id: string,
	kind: MoneyStopKind,
	title: string,
	detail: string,
};

export type MoneyTold = "statement" | "app_so_far" | "app_alone";

export type MoneyTransaction = {
	row: MoneyRow,
	account: string,
	accountName: string,
	time: string | null,
	note: string,
	after: MoneyDayBalance | null,
	afterWith: string[],
	told: MoneyTold,
	net: MoneyPoint | null,
	printed: MoneyPrinted[],
	transfer: string | null,
	transferAfter: MoneyDayBalance | null,
	plan: MoneyPlan | null,
	cardsPaid: MoneyCardPaid[],
	canUnlink: boolean,
	onlyThis: boolean,
	payee: MoneyPayee | null,
};

export type MoneyUsed = {
	all: string[],
	people: string[],
	shops: string[],
};

export type MoneyWay = "out" | "in" | "refund" | "transfer" | "loan";

export type MoneyWho = {
	names: MoneyWhoName[],
};

export type MoneyWhoName = {
	face: MoneyFace,
	guess: string | null,
	suggested: string | null,
	total: number,
	payments: number,
	since: string,
	latest: MoneyWhoPayment[],
};

export type MoneyWhoPayment = {
	date: string,
	account: string,
	amount: number,
	message: string | null,
};

export type MoneyWhoStrip = {
	count: number,
	guessed: number,
	total: number,
	faces: MoneyFace[],
};

/** `module_query` names, inputs and results. */
export type MoneyQueries = {
	overview: { input: null; result: MoneyOverview };
	transactions: { input: MoneyListInput; result: MoneyList };
	transaction: { input: MoneyIdInput; result: MoneyTransaction };
	payee: { input: MoneyIdInput; result: MoneyPayee };
	monthly: { input: null; result: MoneyMonthly };
	balances: { input: MoneyBalancesInput; result: MoneyBalances };
	analysis: { input: MoneyAnalysisInput; result: MoneyAnalysis };
	account: { input: MoneyAccountInput; result: MoneyAccountPage };
	who: { input: null; result: MoneyWho };
	stop: { input: MoneyIdInput; result: MoneyStop };
	holdings: { input: null; result: MoneyHoldings };
	mail: { input: null; result: MoneyMail };
};

/** `module_act` names and inputs. Each returns an `Outcome`. */
export type MoneyActs = {
	add_file: { input: MoneyFileInput };
	set_up_again: { input: null };
	password: { input: MoneyPasswordInput };
	accept_account: { input: MoneyAcceptInput };
	count_anyway: { input: MoneyIdInput };
	leave_out: { input: MoneyIdInput };
	categorise: { input: MoneyCategoriseInput };
	place: { input: MoneyPlaceInput };
	rename_payee: { input: MoneyRenameInput };
	note: { input: MoneyNoteInput };
	not_transfer: { input: MoneyIdInput };
	category_save: { input: MoneyCategoryInput };
	category_remove: { input: MoneyCategoryRemoveInput };
	rename_account: { input: MoneyRenameInput };
	rename_group: { input: MoneyRenameInput };
	password_save: { input: MoneyPasswordSaveInput };
	password_remove: { input: MoneyIdInput };
	statement_remove: { input: MoneyIdInput };
	mail_find: { input: null };
	mail_sender: { input: MoneySenderInput };
	mail_check: { input: null };
};

export const CONTRACT = "e0642d9a8cdc";
