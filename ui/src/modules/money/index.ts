import {
  type Action,
  defineModule,
  type ItemContext,
  type ItemView,
} from '../../lib/modules/types';
import { money as amount } from '../format';
import AddPayment from './AddPayment.svelte';
import { acts, load, type MoneyData, type Payment } from './adapter';
import { parseAmount } from './amount';
import Budget from './Budget.svelte';
import PaymentBody from './PaymentBody.svelte';
import { CONTRACT } from './types';

const NEW = 'new:payment';
const row = (t: Payment) => ({
  id: t.id,
  title: t.payee,
  sub: t.category ?? 'No category yet',
  extra: t.at,
  meta: amount(t.amount),
  amount: true,
});

function add(data: MoneyData, { drafts }: ItemContext): ItemView {
  const keys = ['payee', 'amount', 'category'].map((k) => `money:${NEW}:${k}`);
  const read = (i: number) => drafts.get(keys[i]!) ?? '';
  const value = parseAmount(read(1));
  return {
    title: 'Add a payment',
    meta: '',
    name: 'the new payment',
    body: { component: AddPayment, props: { categories: data.categories.map((c) => c.name) } },
    drafts: keys,
    hints: ['⌘↵ add'],
    actions: [
      {
        label: value === null ? 'Add payment' : `Add ${amount(value)}`,
        style: 'primary',
        main: true,
        errorField: 'c-amount',
        check: () => {
          if (!read(0).trim()) return { field: 'c-payee', message: 'Say who you paid.' };
          if (!read(1).trim()) return { field: 'c-amount', message: 'Enter an amount.' };
          if (value === null) {
            return {
              field: 'c-amount',
              message: 'Enter up to 1,000,000.00, written like 1,000.50 or 12,50.',
            };
          }
          if (!read(2)) return { field: null, message: 'Choose a category.' };
          return null;
        },
        act: () => acts.add(read(0).trim(), value!, read(2)),
      },
      { label: 'Cancel', close: true },
    ],
  };
}

function payment(data: MoneyData, t: Payment): ItemView {
  // Changing a category is a correction, not a completion: stay on the payment.
  const file = (category: string): Action => ({
    label: `File as ${category}`,
    stays: !!t.category,
    act: () => acts.categorise(t.id, category),
  });
  const nothing: Action = { label: '', run: () => {} };
  const categories = data.categories.map((c) => c.name);
  const total = data.categories.find((c) => c.name === t.category)?.total;
  return {
    title: t.payee,
    meta: `Paid ${t.at === 'Today' ? 'today' : t.at}`,
    name: t.payee,
    body: {
      component: PaymentBody,
      props: {
        transaction: t,
        categories,
        total: total === undefined ? null : amount(total),
        pick: (c: string) => (c === t.category ? nothing : file(c)),
      },
    },
    actions:
      t.category || !t.suggest
        ? [{ label: 'Done', main: true, close: true }]
        : [{ ...file(t.suggest), style: 'primary', main: true }],
    keys: Object.fromEntries(
      categories.map((c, i) => [String(i + 1), c === t.category ? nothing : file(c)]),
    ),
    hints: [`1 to ${categories.length} choose`],
    commands: [
      ...(!t.category && t.suggest
        ? [{ label: `File as ${t.suggest}`, icon: 'check' as const, action: file(t.suggest) }]
        : []),
      {
        label: 'Categorise',
        icon: 'tag',
        choices: {
          prompt: 'Choose a category',
          options: categories.map((c) => ({
            label: c,
            hint: t.category === c ? 'Current' : '',
            action: c === t.category ? nothing : file(c),
          })),
        },
      },
    ],
  };
}

export const money = defineModule<MoneyData>({
  id: 'money',
  contract: CONTRACT,
  icon: 'money',
  tint: 'money',
  shortcuts: [['Choose a category', '1 to 4']],
  shortAction: (label) => (label.startsWith('File as ') ? 'File' : label),
  emptyData: { month: '', limit: 0, spent: 0, categories: [], payments: [] },
  load,
  list(data, filter) {
    const only = filter && filter !== 'All' ? filter : null;
    const shown = data.payments.filter((t) => !only || t.category === only);
    return {
      count: data.month,
      filters: ['All', ...data.categories.map((c) => c.name)],
      summary: { component: Budget, props: { data } },
      sections: [{ label: only ?? 'All payments', rows: shown.map(row) }],
      empty: {
        title: 'No payments',
        text: only ? `Nothing filed under ${only} this month.` : 'Payments you add appear here.',
      },
    };
  },
  item(data, id, context) {
    if (id === NEW) return add(data, context);
    const t = data.payments.find((x) => x.id === id);
    return t ? payment(data, t) : null;
  },
  entries: (data) =>
    data.payments.map((t) => ({
      id: t.id,
      label: t.payee,
      hint: `${amount(t.amount)}, ${t.at}`,
      section: 'Payments',
    })),
  newItems: [{ id: NEW, label: 'Add a payment', short: 'Add' }],
});
