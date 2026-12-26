// Generated from Rust by `make bindings`. Do not edit by hand.

export type MailDetail = {
	id: string,
	from: string,
	org: string,
	subject: string,
	at: string,
	to: string,
	body: string[],
	unread: boolean,
	replied: boolean,
	archived: boolean,
	needsReply: boolean,
	draft: {
	tone: "brief" | "neutral" | "warm",
	brief: string,
	neutral: string,
	warm: string,
} | null,
	writing: { state: "off" } | { state: "ready" } | { state: "busy" } | { state: "failed"; reason: string },
	written: {
	number: number,
	tone: "brief" | "neutral" | "warm",
	text: string,
} | null,
};

export type MailIdInput = {
	id: string,
};

export type MailList = {
	unread: number,
	account: string,
	mails: MailRow[],
};

export type MailListInput = {
	filter?: "all" | "unread" | null,
};

export type MailRow = {
	id: string,
	from: string,
	org: string,
	subject: string,
	at: string,
	unread: boolean,
	replied: boolean,
	needsReply: boolean,
};

export type ReplyInput = {
	id: string,
	text: string,
};

export type SendInput = {
	to: string,
	subject: string,
	body: string,
};

export type WriteReplyInput = {
	id: string,
	tone: "brief" | "neutral" | "warm",
};

/** `module_query` names, inputs and results. */
export type MailQueries = {
	list: { input: MailListInput; result: MailList };
	read: { input: MailIdInput; result: MailDetail };
};

/** `module_act` names and inputs. Each returns an `Outcome`. */
export type MailActs = {
	reply: { input: ReplyInput };
	archive: { input: MailIdInput };
	no_reply_needed: { input: MailIdInput };
	send: { input: SendInput };
	write_reply: { input: WriteReplyInput };
	stop_writing: { input: MailIdInput };
};

export const CONTRACT = "bf30573b9d2c";
