// Generated from Rust by `make bindings`. Do not edit by hand.

export type ResumeDetail = {
	id: string,
	name: string,
	edited: string,
	usedBy: number,
	isDefault: boolean,
	paper: {
		name: string,
		title: string,
		summary: string,
		experience: string,
		skills: string,
	},
};

export type ResumeIdInput = {
	id: string,
};

export type ResumeList = {
	versions: Version[],
};

export type Version = {
	id: string,
	name: string,
	edited: string,
	usedBy: number,
	isDefault: boolean,
};

/** `module_query` names, inputs and results. */
export type ResumeQueries = {
	list: { input: null; result: ResumeList };
	detail: { input: ResumeIdInput; result: ResumeDetail };
};

/** `module_act` names and inputs. Each returns an `Outcome`. */
export type ResumeActs = {
	use_for_new: { input: ResumeIdInput };
};

export const CONTRACT = "4e6b6ffa107c";
