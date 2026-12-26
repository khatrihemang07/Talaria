/** The one place that knows Transactions' query and action names and the shape of their results. */
import type { Query } from '../query';
import type { MoneyActs, MoneyList, MoneyQueries, Payment } from './types';

export type { Payment };
export type MoneyData = MoneyList;

export async function load(query: Query): Promise<MoneyData> {
  const input: MoneyQueries['list']['input'] = {};
  return (await query('list', input)) as MoneyQueries['list']['result'];
}

const act = <K extends keyof MoneyActs>(name: K, input: MoneyActs[K]['input']) => ({ name, input });

export const acts = {
  categorise: (id: string, category: string) => act('categorise', { id, category }),
  add: (payee: string, amount: number, category: string) => act('add', { payee, amount, category }),
};
