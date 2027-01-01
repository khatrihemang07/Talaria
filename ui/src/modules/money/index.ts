import {
  defineModule,
  type ItemContext,
  type ItemRead,
  type ItemView,
  type ScreenHost,
} from '../../lib/modules/types';
import { SETTING } from '../../shell/setting-names';
import AddBody from './AddBody.svelte';
import { ask, load, type MoneyData, NEW, payeeId, stopId } from './adapter';
import { dayShort, rupees } from './format';
import { showEvery } from './go';
import MoneySettings from './MoneySettings.svelte';
import PayeeBody from './PayeeBody.svelte';
import Picker from './Picker.svelte';
import Screen from './Screen.svelte';
import { stopItem } from './stops';
import Tools from './Tools.svelte';
import TransactionBody from './TransactionBody.svelte';
import { CONTRACT, type MoneyPayee, type MoneyTransaction } from './types';
import Who from './Who.svelte';

const after = (id: string) => id.slice(id.indexOf(':') + 1);
const done = { label: 'Done', main: true, close: true };

function add(): ItemView {
  return {
    title: 'Add statements',
    meta: '',
    name: 'the new statements',
    body: { component: AddBody, props: {} },
    actions: [{ label: 'Cancel', close: true }],
  };
}

function payee(id: string, context: ItemContext): ItemView {
  const got = (context.read ?? { state: 'loading' }) as ItemRead<MoneyPayee>;
  const gone = got.state === 'missing';
  return {
    title: gone ? 'Not found' : (got.value?.face.name ?? 'Payee'),
    meta: '',
    name: got.value?.face.name ?? 'this payee',
    body: { component: PayeeBody, props: { read: got, id } },
    actions: [done],
  };
}

function transaction(context: ItemContext): ItemView {
  const got = (context.read ?? { state: 'loading' }) as ItemRead<MoneyTransaction>;
  const t = got.state === 'missing' ? undefined : got.value;
  const name = t?.row.face.name ?? (got.state === 'missing' ? 'Not found' : 'Payment');
  const counted = t && (t.row.way === 'out' || t.row.way === 'refund');
  const title = `Category for ${name}`;
  const category = counted && {
    label: 'Choose a category',
    panel: {
      kind: 'menu' as const,
      label: title,
      width: 376,
      component: Picker,
      props: {
        title,
        current: t.row.category,
        ids: [t.row.id],
        payee: t.payee && {
          id: t.payee.face.id,
          name: t.payee.face.name,
          payments: t.payee.payments,
        },
      },
    },
  };
  return {
    title: name,
    meta: t ? `${dayShort(t.row.date)} · ${rupees(t.row.amount, true)}` : '',
    name,
    body: { component: TransactionBody, props: { read: got } },
    actions: [done],
    keys: category ? { c: category } : {},
    hints: category ? ['C category'] : [],
    commands: category ? [{ label: 'Choose a category', icon: 'tag', action: category }] : [],
  };
}

export const money = defineModule<MoneyData>({
  id: 'money',
  contract: CONTRACT,
  icon: 'money',
  tint: 'money',
  shortcuts: [
    ['Search transactions', '/'],
    ['Select a payment', 'X'],
    ['Choose a category', 'C'],
  ],
  shortAction: (label) => (label === 'Enter password' ? 'Enter' : label),
  emptyData: {
    overview: null,
    list: null,
    asked: '',
    monthly: null,
    balances: null,
    balancesOf: '',
    analysis: null,
    analysisOf: '',
    account: null,
    accountOf: '',
  },
  queried: true,
  load,
  open: (query, id) => {
    if (id.startsWith('stop:')) return ask(query, 'stop', { id: after(id) });
    if (id.startsWith('payee:')) return ask(query, 'payee', { id: after(id) });
    return ask(query, 'transaction', { id });
  },
  // A password being tried is asked after until the engine knows.
  arriving: (value) => ((value as { trying?: boolean }).trying ? 'long' : false),
  // The screen draws itself; this is what stands where it has not.
  // `more`: a dialog stepping to the end of the list asks for the next page.
  list: (data) => ({
    count: '',
    more: !!data.list?.next,
    sections: [],
    empty: { title: 'No statements yet', text: 'Add your bank and card statements.' },
  }),
  screen: Screen,
  tools: Tools,
  settings: MoneySettings,
  subpages: {
    mail: SETTING.moneyMail,
    accounts: SETTING.moneyAccounts,
    statements: SETTING.moneyStatements,
    passwords: SETTING.moneyPasswords,
    categories: SETTING.moneyCategories,
  },
  settingsRows: [
    { name: SETTING.moneyMail, subpage: 'mail' },
    { name: SETTING.moneyFromMail, subpage: 'mail' },
    { name: SETTING.moneyAccounts, subpage: 'accounts' },
    { name: SETTING.moneyStatements, subpage: 'statements' },
    { name: SETTING.moneyPasswords, subpage: 'passwords' },
    { name: SETTING.moneyCategories, subpage: 'categories' },
  ],
  item(data, id, context) {
    if (id === NEW) return add();
    if (id.startsWith('new:')) return null;
    if (id.startsWith('stop:')) return stopItem(data, after(id), context);
    if (id.startsWith('payee:')) return payee(after(id), context);
    return transaction(context);
  },
  entries(data) {
    const stops = (data.overview?.stops ?? []).map((s) => ({
      id: stopId(s.id),
      label: s.title,
      hint: s.detail,
      section: 'Waiting',
    }));
    const listed = data.list
      ? data.list.days.flatMap((d) => d.rows)
      : (data.overview?.month?.largest ?? []);
    const payments = listed.map((r) => ({
      id: r.id,
      label: r.face.name,
      hint: `${rupees(r.amount)}, ${dayShort(r.date)}`,
      section: 'Transactions',
    }));
    const payees = (data.monthly?.groups.flatMap((g) => g.rows) ?? []).map((r) => ({
      id: payeeId(r.face.id!),
      label: r.face.name,
      hint: `${rupees(r.amount)} a month`,
      section: 'Every month',
    }));
    return [...stops, ...payments, ...payees];
  },
  places: (data) => [
    { label: 'Overview', go: (host) => host.setView({ place: 'overview' }) },
    { label: 'Balances', go: (host) => host.setView({ place: 'balances' }) },
    { label: 'Analysis', go: (host) => host.setView({ place: 'analysis' }) },
    { label: 'Every month', go: showEvery },
    ...(data.overview?.who.count
      ? [
          {
            label: 'Who is this?',
            go: (host: ScreenHost) => {
              host.setView({ place: 'overview' });
              host.panel({ kind: 'modal', label: 'Who is this?', component: Who });
            },
          },
        ]
      : []),
  ],
  newItems: [{ id: NEW, label: 'Add statements', short: 'Add' }],
});
