/** Where the user is in Transactions, which stays while they are elsewhere. */
import type { MoneyDirection, MoneyListInput, MoneyOverviewInput } from './types';

export type Place = 'overview' | 'transactions' | 'monthly';

export const PLACES: { value: Place; label: string }[] = [
  { value: 'overview', label: 'Overview' },
  { value: 'transactions', label: 'Transactions' },
  { value: 'monthly', label: 'Every month' },
];

export type View = {
  place: Place;
  /** The month on Overview; the engine's choice when absent. */
  month?: string;
  /** The last month of the chart. */
  until?: string;
  /** The month the list is of: the one on Overview when absent, every month when empty. */
  tmonth?: string;
  category?: string;
  account?: string;
  direction?: MoneyDirection;
  payee?: string;
  /** What the filter's chip says. */
  payeeName?: string;
  search?: string;
  /** The place a press led from, where Back returns. None once the user picks a place. */
  from?: Place;
};

export const viewOf = (state: unknown): View => ({ place: 'overview', ...(state as object) });

/** Only what is set goes, so that the same question is the same saved copy. */
const set = <T extends object>(input: T) =>
  Object.fromEntries(Object.entries(input).filter(([, v]) => v)) as T;

export const overviewInput = (v: View): MoneyOverviewInput =>
  set({ month: v.month, until: v.until });

export function listInput(v: View, shown: string | undefined): MoneyListInput {
  // A search looks through every month.
  const month = v.search ? undefined : (v.tmonth ?? shown);
  const { category, account, direction, payee, search } = v;
  return set({ month, category, account, direction, payee, search });
}

/** What is filtered by, to be shown everything again. */
export const EVERYTHING = {
  tmonth: '',
  category: undefined,
  account: undefined,
  direction: undefined,
  payee: undefined,
  payeeName: undefined,
  search: undefined,
};
