/** The one place that knows Transactions' query and action names and the shape of their results. */

import { ApiError } from '../../lib/client/client';
import type { Query } from '../query';
import type {
  MoneyActs,
  MoneyAnalysis,
  MoneyBalances,
  MoneyList,
  MoneyMonthly,
  MoneyOverview,
  MoneyQueries,
} from './types';
import { analysisInput, listInput, monthEnd, overviewInput, type View, viewOf } from './view';

export type MoneyData = {
  overview: MoneyOverview | null;
  /** The pages of the list asked for, where the list is what is shown. */
  list: MoneyList | null;
  /** What `list` was asked with. */
  asked: string;
  monthly: MoneyMonthly | null;
  balances: MoneyBalances | null;
  /** The day `balances` was wanted for. */
  balancesOf: string;
  analysis: MoneyAnalysis | null;
  /** What `analysis` was asked with. */
  analysisOf: string;
};

export const ask = <K extends keyof MoneyQueries>(
  query: Query,
  name: K,
  input: MoneyQueries[K]['input'],
) => query(name, input) as Promise<MoneyQueries[K]['result']>;

/**
 * A question the engine refuses must never lock its place: the next simpler one is asked in its
 * stead. The answer still counts as the one to what was asked, so that it is shown.
 */
async function orElse<K extends keyof MoneyQueries>(
  query: Query,
  name: K,
  ...inputs: MoneyQueries[K]['input'][]
): Promise<MoneyQueries[K]['result']> {
  const [input, ...others] = inputs;
  // The same question is not put twice.
  const rest = others.filter((o) => JSON.stringify(o) !== JSON.stringify(input));
  try {
    return await ask(query, name, input!);
  } catch (error) {
    if (!rest.length || !(error instanceof ApiError) || error.code !== 'validation') throw error;
    return orElse(query, name, ...rest);
  }
}

async function list(query: Query, view: View, shown: string | undefined, pages: number) {
  const input = listInput(view, shown);
  const plain = shown ? { month: shown } : {};
  let used = input;
  const first = await ask(query, 'transactions', input).catch((error) => {
    if (!(error instanceof ApiError) || error.code !== 'validation') throw error;
    used = plain;
    if (JSON.stringify(plain) === JSON.stringify(input)) throw error;
    return ask(query, 'transactions', plain);
  });
  const days = [...first.days];
  let next = first.next;
  for (let n = 1; n < pages && next; n++) {
    const page = await ask(query, 'transactions', { ...used, after: next });
    days.push(...page.days);
    next = page.next;
  }
  return { list: { ...first, days, next }, asked: JSON.stringify(input) };
}

/** The day Balances shows: the one chosen, else the last of the month on Overview. */
export const dayWanted = (view: View, shown: string | undefined) =>
  view.day ?? (shown ? monthEnd(shown) : '');

async function balances(query: Query, view: View, shown: string | undefined) {
  const day = dayWanted(view, shown);
  let got = await orElse(query, 'balances', day ? { day } : {}, {});
  // The month still running ends ahead of today.
  if (!view.day && got.day > got.today) got = await ask(query, 'balances', { day: got.today });
  return { balances: got, balancesOf: day };
}

/** Analysis and what goes out every month, neither of which waits for the overview. */
async function analyse(query: Query, view: View) {
  const input = analysisInput(view);
  // An account chosen for the balance may have gone since: Net balance then takes its place.
  const read = orElse(query, 'analysis', input, { ...input, account: undefined }, {});
  const [analysis, monthly] = await Promise.all([read, ask(query, 'monthly', null)]);
  return { analysis, monthly, analysisOf: JSON.stringify(input) };
}

/** The month the overview showed last with none chosen: what it will most likely show again. */
let newest: string | undefined;

export async function load(
  query: Query,
  given: { filter: string; pages: number; state?: unknown } = { filter: '', pages: 1 },
): Promise<MoneyData> {
  const view = viewOf(given.state);
  const asking = orElse(query, 'overview', overviewInput(view), {});
  // The list and the balances are asked for beside the overview where their month or day can
  // be told beforehand.
  const guess = view.month ?? newest;
  const told = !!view.search || view.tmonth !== undefined || !!guess;
  const early =
    view.place === 'transactions' && told ? list(query, view, guess, given.pages) : null;
  const sooner =
    view.place === 'balances' && (view.day || guess) ? balances(query, view, guess) : null;
  const analysing = view.place === 'analysis' ? analyse(query, view) : null;
  // Looked at below, unless the overview fails first.
  early?.catch(() => {});
  sooner?.catch(() => {});
  analysing?.catch(() => {});
  const overview = await asking;
  const shown = overview.month?.month;
  if (!view.month) newest = shown;
  const data: MoneyData = {
    overview,
    list: null,
    asked: '',
    monthly: null,
    balances: null,
    balancesOf: '',
    analysis: null,
    analysisOf: '',
  };
  if (view.place === 'transactions') {
    // A guess that turned out another question is asked again, so that the two agree.
    const same = JSON.stringify(listInput(view, guess)) === JSON.stringify(listInput(view, shown));
    Object.assign(data, await ((same && early) || list(query, view, shown, given.pages)));
  } else if (view.place === 'balances') {
    const same = dayWanted(view, guess) === dayWanted(view, shown);
    Object.assign(data, await ((same && sooner) || balances(query, view, shown)));
  } else if (analysing) Object.assign(data, await analysing);
  return data;
}

export const act = <K extends keyof MoneyActs>(name: K, input: MoneyActs[K]['input']) => ({
  name,
  input,
});

/** Ids that are not a transaction's. */
export const NEW = 'new:files';
export const stopId = (id: string) => `stop:${id}`;
export const payeeId = (id: string) => `payee:${id}`;
