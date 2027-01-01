/** Where the user is in Transactions, which stays while they are elsewhere. */
import type {
  MoneyAccountInput,
  MoneyAnalysisInput,
  MoneyDirection,
  MoneyListInput,
  MoneyPeriodKind,
  MoneySpan,
} from './types';

export type Place = 'analysis' | 'transactions' | 'accounts';

export const PLACES: { value: Place; label: string }[] = [
  { value: 'analysis', label: 'Analysis' },
  { value: 'transactions', label: 'Transactions' },
  { value: 'accounts', label: 'Accounts' },
];

export type View = {
  place: Place;
  /** The place a press led from, where Back returns. None once the user picks a place. */
  from?: Place;
  /** The same for an account's page opened from another place than Accounts. */
  via?: Place;
  /** The groups unfolded on Accounts, and as `older:` their older accounts. */
  folds?: string[];

  /** Analysis's kind of period: this month when absent. */
  period?: MoneyPeriodKind;
  /** Its days, where the arrows or From and To chose them. */
  span?: MoneySpan;
  /** The account its balance is of: Net balance when absent. */
  of?: string;

  /** The day of Accounts: today when absent. */
  day?: string;
  /** The account or group whose own page is open in Accounts. */
  open?: string;
  /** That page's period, twelve months when absent, and its days. */
  aperiod?: MoneyPeriodKind;
  aspan?: MoneySpan;

  /* The list, in Transactions and on an account's page. */
  /** The month jumped to, `2026-11`: the list starts with its newest day. The newest when absent. */
  at?: string;
  /** How many pages of newer days were asked for above that month. */
  up?: number;
  /** The first and last day listed. Either may stand alone. */
  tfrom?: string;
  tto?: string;
  category?: string;
  /** An account or a group. On an account's page, `open` takes its place. */
  account?: string;
  direction?: MoneyDirection;
  payee?: string;
  /** What the filter's chip says. */
  payeeName?: string;
  search?: string;
};

/** Places of earlier versions, which a device may remember. */
const kept = (place: string): Place =>
  place === 'transactions'
    ? place
    : ['balances', 'accounts'].includes(place)
      ? 'accounts'
      : 'analysis';

/** Why the engine would refuse a day, `2026-11-30`, or nothing. */
export function dayRefused(day: string): string {
  const real = /^\d{4}-\d\d-\d\d$/.test(day) && !Number.isNaN(Date.parse(`${day}T00:00:00Z`));
  if (!real || new Date(`${day}T00:00:00Z`).toISOString().slice(0, 10) !== day)
    return 'That is not a real date.';
  if (day < '2000-01-01') return 'Choose a day from 2000 on.';
  return day > '2100-12-31' ? 'Choose a day up to 2100.' : '';
}
const good = (day: string | undefined) => (day && !dayRefused(day) ? day : undefined);
/** Ten years and a few days, the longest period the engine takes. */
export const LONGEST = 3660;

const KINDS = ['this_month', 'last_month', 'three', 'six', 'twelve', 'all', 'custom'];
/** A kind and its days as remembered: nothing of them where the engine would refuse either. */
function sound(kind: MoneyPeriodKind | undefined, span: MoneySpan | undefined) {
  const days = (from: string, to: string) => (Date.parse(to) - Date.parse(from)) / 86_400_000;
  const whole =
    !!span &&
    !!good(span.from) &&
    !!good(span.to) &&
    span.from <= span.to &&
    days(span.from, span.to) <= LONGEST;
  const known = kind && KINDS.includes(kind) ? kind : undefined;
  // Days of the user's own are nothing without them.
  return {
    kind: known === 'custom' && !whole ? undefined : known,
    span: whole && known ? span : undefined,
  };
}

export function viewOf(state: unknown): View {
  const view = { place: 'analysis', ...(state as object) } as View;
  const main = sound(view.period, view.span);
  const own = sound(view.aperiod, view.aspan);
  const crossed = !!view.tfrom && !!view.tto && view.tfrom > view.tto;
  const place = kept(view.place);
  // Two places of an earlier version may be one now, and Back would lead where the user is.
  const from = view.from && kept(view.from);
  return {
    ...view,
    place,
    from: from === place ? undefined : from,
    via: view.via && kept(view.via),
    period: main.kind,
    span: main.span,
    aperiod: own.kind,
    aspan: own.span,
    day: good(view.day),
    at: view.at && good(`${view.at}-01`) ? view.at : undefined,
    tfrom: crossed ? undefined : good(view.tfrom),
    tto: crossed ? undefined : good(view.tto),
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

/** What is asked of the list, without which page. On an account's page it is of that account. */
export function listInput(v: View): MoneyListInput {
  const { category, direction, payee, search, tfrom: from, tto: to } = v;
  const account = v.place === 'accounts' ? v.open : v.account;
  return set({ from, to, category, account, direction, payee, search });
}
/** The first day after the month jumped to, which `after` takes to start with its newest. */
export function jumpOf(v: View): string | undefined {
  if (!v.at) return undefined;
  const [year, month] = v.at.split('-').map(Number);
  return new Date(Date.UTC(year!, month!, 1)).toISOString().slice(0, 10);
}

export const analysisInput = (v: View): MoneyAnalysisInput =>
  set({ kind: v.period, span: v.span, account: v.of });
export const accountInput = (v: View): MoneyAccountInput =>
  set({ id: v.open ?? '', kind: v.aperiod, span: v.aspan });

/** What is filtered by, to be shown everything again. */
export const EVERYTHING = {
  at: undefined,
  up: undefined,
  tfrom: undefined,
  tto: undefined,
  category: undefined,
  account: undefined,
  direction: undefined,
  payee: undefined,
  payeeName: undefined,
  search: undefined,
};
