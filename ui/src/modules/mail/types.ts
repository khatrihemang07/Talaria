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
};

export const CONTRACT = "360970b3a06b";
