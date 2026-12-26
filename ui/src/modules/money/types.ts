// Generated from Rust by `make bindings`. Do not edit by hand.

export type AddPaymentInput = {
	payee: string,
	amount: number,
	category: string,
};

export type CategoriseInput = {
	id: string,
	category: string,
};

export type MoneyList = {
	month: string,
	limit: number,
	spent: number,
	categories: {
		name: string,
		total: number,
	}[],
	payments: Payment[],
};

export type MoneyListInput = {
	category?: string | null,
};

export type Payment = {
	id: string,
	payee: string,
	at: string,
	amount: number,
	category: string | null,
	suggest: string | null,
};

export type PaymentIdInput = {
	id: string,
};

/** `module_query` names, inputs and results. */
export type MoneyQueries = {
	list: { input: MoneyListInput; result: MoneyList };
	detail: { input: PaymentIdInput; result: Payment };
};

/** `module_act` names and inputs. Each returns an `Outcome`. */
export type MoneyActs = {
	categorise: { input: CategoriseInput };
	add: { input: AddPaymentInput };
};

export const CONTRACT = "54e14d71819e";
