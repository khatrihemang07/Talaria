// Generated from Rust by `make bindings`. Do not edit by hand.

export type Application = {
	kind?: string,
	company?: string,
	title?: string,
	number?: string,
	sentence?: string,
};

export type MailAiUse = {
	requests: number,
	usd: number | null,
};

export type MailAsking = { state: "idle" } | { state: "busy" } | { state: "failed"; reason: string };

export type MailBig = {
	over: string,
	big: string,
	under: string,
	tone: string,
};

export type MailCompanyInput = {
	company: string,
};

export type MailConnectInput = {
	client: string,
};

export type MailConversation = {
	id: string,
	subject: string,
	unread: boolean,
	inInbox: boolean,
	messages: MailMessage[],
	replyTo: MailPerson[],
	replyAll: MailPerson[],
	writing: MailWriting,
	written: MailWritten | null,
	gmailUrl: string,
	record?: MailRecord | null,
	thing?: MailThing | null,
};

export type MailDelivery = { state: "sent" } | { state: "waiting" } | { state: "sending" } | { state: "queued"; reason: string } | { state: "held" } | { state: "failed"; reason: string };

export type MailDropInput = {
	ids: string[],
	reason: string,
};

export type MailFile = {
	id: string,
	name: string,
	mime: string,
	size: number,
	state: MailFileState,
};

export type MailFileInput = {
	message: string,
	file: string,
};

export type MailFilePart = {
	data: string,
	next: number | null,
};

export type MailFilePartInput = {
	message: string,
	file: string,
	offset: number,
};

export type MailFileState = { state: "remote" } | { state: "fetching" } | { state: "here" } | { state: "saved"; name: string } | { state: "failed"; reason: string };

export type MailFilter = "inbox" | "unread" | "all";

export type MailFlagInput = {
	ids: string[],
	on: boolean,
};

export type MailFolder = {
	id: string,
	name: string,
	about: string,
	icon: string,
	form: string,
	folded: boolean,
	hidden: boolean,
	count: number,
	fresh: number,
	line: string,
	senders: MailSender[],
	sections: MailSection[],
};

export type MailFolderHideInput = {
	id: string,
	on: boolean,
};

export type MailFolderInput = {
	id: string,
	archived?: string | null,
	section?: string | null,
	before?: string | null,
};

export type MailFolderMergeInput = {
	from: string,
	into: string,
};

export type MailFolderOrderInput = {
	id: string,
	parent: string | null,
	before: string | null,
};

export type MailFolderPreviewInput = {
	id?: string | null,
	name?: string,
	about?: string,
	section?: string | null,
};

export type MailFolderRemoveInput = {
	id: string,
};

export type MailFolderSaveInput = {
	id?: string | null,
	parent?: string | null,
	name: string,
	about: string,
	form?: string | null,
	icon?: string | null,
	ids?: string[] | null,
};

export type MailFolderView = {
	id: string,
	name: string,
	about: string,
	sections: MailSectionItems[],
};

export type MailIdInput = {
	id: string,
};

export type MailIdsInput = {
	ids: string[],
};

export type MailImages = "none" | "loading" | "loaded" | "partly";

export type MailInbox = {
	waiting: number,
	unreadYet: MailItem[],
	unsorted: number,
	unsortedYet: MailItem[],
	hidden: number,
	needs: MailItem[],
	unsure: MailItem[],
	more: number,
};

export type MailItem = {
	id: string,
	thing: string | null,
	who: string,
	domain: string,
	headline: string,
	detail: string,
	at: string,
	unread: boolean,
	starred: boolean,
	files: boolean,
	count: number,
	need: Need | null,
	amount: string | null,
	big: MailBig | null,
	steps: MailStep[] | null,
	state: string,
	code: string | null,
	place: string | null,
	done: boolean,
	dropped: boolean,
	unsent: boolean,
	ignored: boolean,
	facts: ([string, string])[],
	direction: string | null,
	person: boolean,
};

export type MailKeepInput = {
	address: string,
	on: boolean,
};

export type MailList = {
	mailbox: Mailbox,
	unread: number,
	rows: MailRow[],
	items?: MailItem[],
	next: string | null,
};

export type MailListInput = {
	filter?: MailFilter,
	place?: MailPlace | null,
	before?: string | null,
};

export type MailMessage = {
	id: string,
	from: MailPerson,
	to: MailPerson[],
	cc: MailPerson[],
	at: string,
	mine: boolean,
	snippet: string,
	text: string,
	html: string | null,
	images: MailImages,
	files: MailFile[],
	delivery: MailDelivery,
};

export type MailMoveInput = {
	ids: string[],
	section: string,
	only: boolean,
};

export type MailOverview = {
	mailbox: Mailbox,
	sorting: MailSorted,
	needs: number,
	folders: MailFolder[],
	reading: MailReading,
};

export type MailPerson = {
	name: string,
	address: string,
};

export type MailPlace = "all" | "unread" | "starred" | "sent" | "waiting" | "unsorted" | "unsure";

export type MailPreview = {
	ready: boolean,
	items: MailItem[],
	noAi: boolean,
};

export type MailReading = { state: "on" } | { state: "off" } | { state: "no_connection"; reason: string } | { state: "waiting_for_gmail" } | { state: "failing"; reason: string };

export type MailRecord = {
	headline: string,
	detail: string,
	summary: string,
	facts: ([string, string])[],
	who: string,
	sender: string,
	need: Need | null,
	state: string,
	place: string | null,
	how: string,
	done: boolean,
	dropped: boolean,
	reason: string,
	ignored: boolean,
	said: MailSaid[],
	asking: MailAsking,
	offerIgnore: string | null,
	keptFromAi: boolean,
	unreadable: boolean,
	application: Application | null,
	questions: string[],
};

export type MailReplyInput = {
	id: string,
	text: string,
	all: boolean,
	to: string[],
	written: number | null,
};

export type MailRow = {
	id: string,
	who: string,
	subject: string,
	snippet: string,
	at: string,
	unread: boolean,
	inInbox: boolean,
	count: number,
	files: boolean,
	unsent: boolean,
};

export type MailSaid = {
	who: string,
	text: string,
};

export type MailSayInput = {
	id: string,
	text: string,
};

export type MailSearch = {
	items: MailItem[],
	more: number,
};

export type MailSearchInput = {
	text: string,
};

export type MailSection = {
	id: string,
	name: string,
	about: string,
	form: string,
	folded: boolean,
	hidden: boolean,
	count: number,
	fresh: number,
};

export type MailSectionItems = {
	id: string,
	name: string,
	about: string,
	form: string,
	folded: boolean,
	items: MailItem[],
	more: number,
	next: string | null,
	archived: number,
};

export type MailSendInput = {
	to: string,
	subject: string,
	body: string,
};

export type MailSender = {
	who: string,
	domain: string,
};

export type MailSorted = {
	notStarted: boolean,
	turnedOff: boolean,
	on: boolean,
	left: number,
};

export type MailSorting = {
	notStarted: boolean,
	turnedOff: boolean,
	on: boolean,
	left: number,
	folders: MailSortingFolder[],
	unsure: MailItem[],
	unsureCount: number,
	kept: string[],
	ai: MailAiUse,
	reading: MailReading,
	checked: number,
	total: number,
	minutesLeft: number | null,
};

export type MailSortingFolder = {
	id: string,
	name: string,
	count: number,
	items: MailItem[],
};

export type MailStep = {
	name: string,
	at: string,
	done: boolean,
};

export type MailTakeInput = {
	id?: string | null,
	ids?: string[] | null,
};

export type MailThing = {
	id: string,
	kind: string,
	title: string,
	who: string,
	state: string,
	steps: MailStep[],
	conversations: string[],
};

export type MailTone = "brief" | "neutral" | "warm";

export type MailWriteReplyInput = {
	id: string,
	tone: MailTone,
	instruction: string,
};

export type MailWriting = { state: "off" } | { state: "ready" } | { state: "busy" } | { state: "failed"; reason: string };

export type MailWritten = {
	number: number,
	tone: MailTone,
	text: string,
};

export type Mailbox = {
	address: string | null,
	status: MailboxState,
	checkedAt: string | null,
};

export type MailboxState = { state: "disconnected"; reason: string | null } | { state: "connecting" } | { state: "loading"; have: number; reason: string | null } | { state: "ready" } | { state: "behind"; reason: string } | { state: "signed_out"; reason: string };

export type Need = {
	why: string,
	say: string,
	by?: string | null,
};

/** `module_query` names, inputs and results. */
export type MailQueries = {
	overview: { input: null; result: MailOverview };
	inbox: { input: null; result: MailInbox };
	folder: { input: MailFolderInput; result: MailFolderView };
	list: { input: MailListInput; result: MailList };
	search: { input: MailSearchInput; result: MailSearch };
	sorting: { input: null; result: MailSorting };
	folder_preview: { input: MailFolderPreviewInput; result: MailPreview };
	conversation: { input: MailIdInput; result: MailConversation };
	file_part: { input: MailFilePartInput; result: MailFilePart };
};

/** `module_act` names and inputs. Each returns an `Outcome`. */
export type MailActs = {
	opened: { input: MailIdInput };
	done: { input: MailIdsInput };
	drop: { input: MailDropInput };
	reopen: { input: MailIdsInput };
	archive: { input: MailTakeInput };
	to_inbox: { input: MailTakeInput };
	trash: { input: MailIdsInput };
	restore: { input: MailIdsInput };
	star: { input: MailFlagInput };
	unread: { input: MailFlagInput };
	say: { input: MailSayInput };
	ignore: { input: MailCompanyInput };
	unignore: { input: MailCompanyInput };
	move: { input: MailMoveInput };
	folder_save: { input: MailFolderSaveInput };
	folder_merge: { input: MailFolderMergeInput };
	folder_order: { input: MailFolderOrderInput };
	folder_hide: { input: MailFolderHideInput };
	folder_remove: { input: MailFolderRemoveInput };
	sorting_on: { input: null };
	sorting_off: { input: null };
	sorting_start: { input: null };
	sorting_again: { input: null };
	keep_from_ai: { input: MailKeepInput };
	read_again: { input: MailIdInput };
	reply: { input: MailReplyInput };
	send: { input: MailSendInput };
	send_again: { input: MailIdInput };
	discard_unsent: { input: MailIdInput };
	write_reply: { input: MailWriteReplyInput };
	stop_writing: { input: MailIdInput };
	file_get: { input: MailFileInput };
	file_save: { input: MailFileInput };
	check_now: { input: null };
	connect: { input: MailConnectInput };
	connect_cancel: { input: null };
	disconnect: { input: null };
};

export const CONTRACT = "cc3bf9fd3634";
