/** The one place that knows Transactions' query and action names and the shape of their results. */

import { ApiError } from '../../lib/client/client';
import type { Query } from '../query';
import type {
  MoneyAccountPage,
  MoneyActs,
  MoneyAnalysis,
  MoneyBalances,
  MoneyList,
  MoneyMonthly,
  MoneyOverview,
  MoneyQueries,
} from './types';
import { accountInput, analysisInput, jumpOf, listInput, type View, viewOf } from './view';

export type MoneyData = {
  overview: MoneyOverview | null;
  /** The pages of the list asked for, where a list is shown. */
  list: MoneyList | null;
  /** What `list` was asked with: see `listKey`. */
  asked: string;
  monthly: MoneyMonthly | null;
  balances: MoneyBalances | null;
  /** The day `balances` was wanted for, nothing for today. */
  balancesOf: string;
  analysis: MoneyAnalysis | null;
  /** What `analysis` was asked with. */
  analysisOf: string;
  /** The page of one account or group, where one is open, and what it was asked with. */
  account: MoneyAccountPage | null;
  accountOf: string;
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

/** A list and where it starts. More pages either way are the same list. */
export const listKey = (view: View) => JSON.stringify([listInput(view), view.at ?? null]);

async function list(query: Query, view: View, pages: number) {
  let used = listInput(view);
  const after = jumpOf(view);
  const first = await ask(query, 'transactions', after ? { ...used, after } : used).catch(
    (error) => {
      if (!(error instanceof ApiError) || error.code !== 'validation') throw error;
      const plain = used.account && view.place === 'accounts' ? { account: used.account } : {};
      if (JSON.stringify(plain) === JSON.stringify(used) && !after) throw error;
      used = plain;
      return ask(query, 'transactions', plain);
    },
  );
  const days = [...first.days];
  let { next, prev } = first;
  for (let n = 1; n < pages && next; n++) {
    const page = await ask(query, 'transactions', { ...used, after: next });
    days.push(...page.days);
    next = page.next;
  }
  for (let n = 0; n < (view.up ?? 0) && prev; n++) {
    const page = await ask(query, 'transactions', { ...used, before: prev });
    days.unshift(...page.days);
    prev = page.prev;
  }
  return { list: { ...first, days, next, prev }, asked: listKey(view) };
}

async function balances(query: Query, view: View) {
  const day = view.day ?? '';
  return { balances: await orElse(query, 'balances', day ? { day } : {}, {}), balancesOf: day };
}

/** Analysis and what goes out every month. */
async function analyse(query: Query, view: View) {
  const input = analysisInput(view);
  // An account chosen for the balance may have gone since: Net balance then takes its place.
  const read = orElse(query, 'analysis', input, { ...input, account: undefined }, {});
  const [analysis, monthly] = await Promise.all([read, ask(query, 'monthly', null)]);
  return { analysis, monthly, analysisOf: JSON.stringify(input) };
}

/** An account's page. One that has gone leaves it empty, and the screen goes back to Accounts. */
async function account(query: Query, view: View) {
  const input = accountInput(view);
  const gone = (error: unknown) => {
    if (error instanceof ApiError && error.code === 'not_found') return null;
    throw error;
  };
  const page = await orElse(query, 'account', input, { id: input.id }).catch(gone);
  return { account: page, accountOf: JSON.stringify(input) };
}

export async function load(
  query: Query,
  given: { filter: string; pages: number; state?: unknown } = { filter: '', pages: 1 },
): Promise<MoneyData> {
  const view = viewOf(given.state);
  const inside = view.place === 'accounts' && !!view.open;
  const parts: Promise<Partial<MoneyData>>[] = [];
  if (view.place === 'analysis') parts.push(analyse(query, view));
  if (view.place === 'transactions' || inside) parts.push(list(query, view, given.pages));
  if (inside) parts.push(account(query, view));
  else if (view.place === 'accounts') parts.push(balances(query, view));
  const [overview, ...got] = await Promise.all([ask(query, 'overview', null), ...parts]);
  const nothing: MoneyData = {
    overview,
    list: null,
    asked: '',
    monthly: null,
    balances: null,
    balancesOf: '',
    analysis: null,
    analysisOf: '',
    account: null,
    accountOf: '',
  };
  return Object.assign(nothing, ...got) as MoneyData;
}

export const act = <K extends keyof MoneyActs>(name: K, input: MoneyActs[K]['input']) => ({
  name,
  input,
});

/** Ids that are not a transaction's. */
export const NEW = 'new:files';
export const stopId = (id: string) => `stop:${id}`;
export const payeeId = (id: string) => `payee:${id}`;
