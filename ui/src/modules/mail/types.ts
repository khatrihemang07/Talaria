// Generated from Rust by `make bindings`. Do not edit by hand.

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
};

export type MailDelivery = { state: "sent" } | { state: "waiting" } | { state: "sending" } | { state: "queued"; reason: string } | { state: "held" } | { state: "failed"; reason: string };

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

export type MailIdInput = {
	id: string,
};

export type MailImages = "none" | "loading" | "loaded" | "partly";

export type MailList = {
	mailbox: Mailbox,
	unread: number,
	rows: MailRow[],
	next: string | null,
};

export type MailListInput = {
	filter?: MailFilter,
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

export type MailPerson = {
	name: string,
	address: string,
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

export type MailSendInput = {
	to: string,
	subject: string,
	body: string,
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

/** `module_query` names, inputs and results. */
export type MailQueries = {
	list: { input: MailListInput; result: MailList };
	conversation: { input: MailIdInput; result: MailConversation };
	file_part: { input: MailFilePartInput; result: MailFilePart };
};

/** `module_act` names and inputs. Each returns an `Outcome`. */
export type MailActs = {
	opened: { input: MailIdInput };
	archive: { input: MailIdInput };
	to_inbox: { input: MailIdInput };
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

export const CONTRACT = "6d77f291afcd";
