/** Where the user is in Transactions, which stays while they are elsewhere. */
import type {
  MoneyAnalysisInput,
  MoneyDirection,
  MoneyListInput,
  MoneyOverviewInput,
  MoneyPeriodKind,
  MoneySpan,
} from './types';

export type Place = 'overview' | 'transactions' | 'balances' | 'analysis';

export const PLACES: { value: Place; label: string }[] = [
  { value: 'overview', label: 'Overview' },
  { value: 'transactions', label: 'Transactions' },
  { value: 'balances', label: 'Balances' },
  { value: 'analysis', label: 'Analysis' },
];

export type View = {
  place: Place;
  /** The month on Overview; the engine's choice when absent. */
  month?: string;
  /** The last month of the chart. */
  until?: string;
  /** The month the list is of: the one on Overview when absent, every month when empty. */
  tmonth?: string;
  /** The first and last day of the list, in place of a month. */
  tfrom?: string;
  tto?: string;
  /** The day of Balances: the last of the month on Overview when absent. */
  day?: string;
  /** Analysis's kind of period: six months when absent. */
  period?: MoneyPeriodKind;
  /** Its days, where the arrows or From and To chose them. */
  span?: MoneySpan;
  /** The account its balance is of: Net balance when absent. */
  of?: string;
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

/** Every month was a place of its own, and is now the last part of Analysis. */
const kept = (place: string) => (place === 'monthly' ? 'analysis' : (place as Place));

export function viewOf(state: unknown): View {
  const view = { place: 'overview', ...(state as object) } as View;
  return {
    ...view,
    place: kept(view.place),
    ...(view.from && { from: kept(view.from) }),
  };
}

/** The last day of a month, `2026-11-30` of `2026-11`. */
export const monthEnd = (month: string) =>
  new Date(Date.UTC(Number(month.slice(0, 4)), Number(month.slice(5, 7)), 0))
    .toISOString()
    .slice(0, 10);

/** Only what is set goes, so that the same question is the same saved copy. */
const set = <T extends object>(input: T) =>
  Object.fromEntries(Object.entries(input).filter(([, v]) => v)) as T;

export const overviewInput = (v: View): MoneyOverviewInput =>
  set({ month: v.month, until: v.until });

export function listInput(v: View, shown: string | undefined): MoneyListInput {
  // A search looks through everything, and days take a month's place.
  const dated = !v.search && !!(v.tfrom || v.tto);
  const month = v.search || dated ? undefined : (v.tmonth ?? shown);
  const from = dated ? v.tfrom : undefined;
  const to = dated ? v.tto : undefined;
  const { category, account, direction, payee, search } = v;
  return set({ month, from, to, category, account, direction, payee, search });
}

export const analysisInput = (v: View): MoneyAnalysisInput =>
  set({ kind: v.period, span: v.span, account: v.of });

/** What is filtered by, to be shown everything again. */
export const EVERYTHING = {
  tmonth: '',
  tfrom: undefined,
  tto: undefined,
  category: undefined,
  account: undefined,
  direction: undefined,
  payee: undefined,
  payeeName: undefined,
  search: undefined,
};
