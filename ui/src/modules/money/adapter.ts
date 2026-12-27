/** The one place that knows Transactions' query and action names and the shape of their results. */
import type { Query } from '../query';
import type {
  MoneyActs,
  MoneyList,
  MoneyMonthly,
  MoneyOverview,
  MoneyQueries,
} from './types';
import { listInput, overviewInput, type View, viewOf } from './view';

export type MoneyData = {
  overview: MoneyOverview | null;
  /** The pages of the list asked for, where the list is what is shown. */
  list: MoneyList | null;
  /** What `list` was asked with. */
  asked: string;
  monthly: MoneyMonthly | null;
};

export const ask = <K extends keyof MoneyQueries>(
  query: Query,
  name: K,
  input: MoneyQueries[K]['input'],
) => query(name, input) as Promise<MoneyQueries[K]['result']>;

async function list(query: Query, view: View, shown: string | undefined, pages: number) {
  const input = listInput(view, shown);
  const first = await ask(query, 'transactions', input);
  const days = [...first.days];
  let next = first.next;
  for (let n = 1; n < pages && next; n++) {
    const page = await ask(query, 'transactions', { ...input, after: next });
    days.push(...page.days);
    next = page.next;
  }
  return { list: { ...first, days, next }, asked: JSON.stringify(input) };
}

export async function load(
  query: Query,
  given: { filter: string; pages: number; state?: unknown } = { filter: '', pages: 1 },
): Promise<MoneyData> {
  const view = viewOf(given.state);
  const overview = await ask(query, 'overview', overviewInput(view));
  const data: MoneyData = { overview, list: null, asked: '', monthly: null };
  if (view.place === 'transactions') {
    Object.assign(data, await list(query, view, overview.month?.month, given.pages));
  } else if (view.place === 'monthly') data.monthly = await ask(query, 'monthly', null);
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
