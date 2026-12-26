// Generated from Rust by `make bindings`. Do not edit by hand.

export type Application = {
	id: string,
	role: string,
	company: string,
	place: string,
	status: Status,
	at: string,
};

export type ApplicationDetail = {
	id: string,
	role: string,
	company: string,
	place: string,
	status: Status,
	at: string,
	match: string[],
	gap: string | null,
	note: string | null,
	resume: string,
};

export type ApplyIdInput = {
	id: string,
};

export type ApplyList = {
	sent: number,
	interview: number,
	inReview: number,
	applied: number,
	applications: Application[],
};

export type ApplyListInput = {
	status?: Status | null,
};

export type ApproveInput = {
	id: string,
	note?: string | null,
};

export type FindInput = {
	role: string,
};

export type Status = "needs_approval" | "interview" | "in_review" | "applied" | "skipped";

/** `module_query` names, inputs and results. */
export type ApplyQueries = {
	list: { input: ApplyListInput; result: ApplyList };
	detail: { input: ApplyIdInput; result: ApplicationDetail };
};

/** `module_act` names and inputs. Each returns an `Outcome`. */
export type ApplyActs = {
	approve: { input: ApproveInput };
	skip: { input: ApplyIdInput };
	find: { input: FindInput };
};

export const CONTRACT = "a14156338897";
