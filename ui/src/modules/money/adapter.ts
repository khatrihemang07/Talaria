/** The one place that knows Transactions' query and action names and their JSON. */
export type Transaction = {
  id: string;
  payee: string;
  at: string;
  amount: number;
  category: string | null;
  suggest: string | null;
};
export type MoneyData = {
  month: string;
  limit: number;
  spent: number;
  categories: { name: string; total: number }[];
  transactions: Transaction[];
};

export const QUERY = 'list';
export const acts = {
  categorise: (id: string, category: string) => ({ name: 'categorise', input: { id, category } }),
  add: (payee: string, amount: number, category: string) => ({
    name: 'add',
    input: { payee, amount, category },
  }),
};
