/**
 * The fake engine's Transactions: one ledger of invented payments, from which every sum is worked
 * out, so that it stays right after a change and after Undo.
 */
import type {
  MoneyAccount,
  MoneyCategory,
  MoneyColumn,
  MoneyFace,
  MoneyHoldings,
  MoneyKind,
  MoneyList,
  MoneyListInput,
  MoneyMonth,
  MoneyMonthly,
  MoneyMonthState,
  MoneyOverview,
  MoneyOverviewInput,
  MoneyPayee,
  MoneyReader,
  MoneyRow,
  MoneyShare,
  MoneyStatement,
  MoneyStop,
  MoneyTransaction,
  MoneyWay,
  MoneyWho,
} from '../modules/money/types';

export type FakeMoneyOptions = {
  /** Nothing has been added. */
  empty?: boolean;
  reader?: MoneyReader;
  /** Which statements are held back. All three unless said. */
  stops?: ('password' | 'account' | 'figures')[];
  /** This many statements held back, the kinds taking turns. */
  held?: number;
  /** A file being read, and how many after it. */
  reading?: { now: string; waiting: number };
  failed?: { id: string; file: string; reason: string }[];
  /** Nobody is left to place. */
  placed?: boolean;
  /** Rows to a page of the list. */
  page?: number;
};

type Payee = {
  id: string;
  name: string;
  printed: string;
  kind: MoneyKind;
  category: string | null;
};
type Tx = {
  id: string;
  date: string;
  time: string | null;
  payee: string | null;
  /** A transfer's words. */
  name?: string;
  way: MoneyWay;
  amount: number;
  account: string;
  only: string | null;
  note: string;
  printed: string;
  statement: string;
};
type State = {
  categories: MoneyCategory[];
  payees: Payee[];
  txs: Tx[];
  accounts: { id: string; name: string; kind: MoneyAccount['kind']; ending: string }[];
  stops: MoneyStop[];
  statements: MoneyStatement[];
  passwords: { id: string; name: string; opened: string | null }[];
  failed: { id: string; file: string; reason: string }[];
  reading: { now: string | null; waiting: number; done: number };
  reader: MoneyReader;
  queue: string[];
  /** A password typed, being tried: out of the list until then, its place kept. */
  trying: { stop: MoneyStop; at: number; password: string; keep: boolean }[];
};

export const TODAY = '2026-12-26';
/** The months all the savings accounts are in for, up to the one that is partly in. */
const NOW = '2026-12';
const FIRST = '2025-07';

const monthOf = (d: string) => d.slice(0, 7);
function shift(month: string, by: number): string {
  const n = Number(month.slice(0, 4)) * 12 + Number(month.slice(5)) - 1 + by;
  return `${Math.floor(n / 12)}-${String((n % 12) + 1).padStart(2, '0')}`;
}
const span = (until: string) => Array.from({ length: 12 }, (_, i) => shift(until, i - 11));
const day = (month: string, d: number) => `${month}-${String(d).padStart(2, '0')}`;
const NAMES =
  'January February March April May June July August September October November December'.split(
    ' ',
  );
const short = (m: string) => NAMES[Number(m.slice(5)) - 1]!.slice(0, 3);
const ordinal = (n: number) =>
  `${n}${n % 10 === 1 && n !== 11 ? 'st' : n % 10 === 2 && n !== 12 ? 'nd' : n % 10 === 3 && n !== 13 ? 'rd' : 'th'}`;
const inr = (paise: number) =>
  `₹${(paise / 100).toLocaleString('en-IN', { maximumFractionDigits: 2 })}`;
const sum = (list: { amount: number }[]) => list.reduce((n, t) => n + t.amount, 0);

const category = (
  id: string,
  name: string,
  colour: MoneyCategory['colour'],
  icon: MoneyCategory['icon'],
  counts = true,
): MoneyCategory => ({ id, name, colour, icon, counts });

const CATEGORIES = () => [
  category('family', 'Family', 'orange', 'heart'),
  category('home', 'Home and bills', 'blue', 'house'),
  category('groceries', 'Groceries', 'green', 'basket'),
  category('eating_out', 'Eating out', 'gold', 'fork'),
  category('travel', 'Travel and transport', 'teal', 'train'),
  category('shopping', 'Shopping', 'pink', 'bag'),
  category('friends', 'Friends and others', 'violet', 'people'),
  category('loans', 'Loans', 'red', 'bank', false),
  category('investments', 'Investments', 'indigo', 'rising', false),
  category('other', 'Other', 'grey', 'dots'),
  category('unsorted', 'Not sorted', 'grey', 'question'),
];

const ACCOUNTS = (): State['accounts'] => [
  { id: 'bank', name: 'Harbour Bank', kind: 'bank', ending: '4021' },
  { id: 'card', name: 'Harbour Card', kind: 'card', ending: '5310' },
  { id: 'north', name: 'Northway Bank', kind: 'bank', ending: '8874' },
  { id: 'loan', name: 'Northway Loan', kind: 'loan', ending: '2290' },
];

function seed(options: FakeMoneyOptions): State {
  const payees: Payee[] = [];
  const txs: Tx[] = [];
  let n = 0;
  let random = 7;
  const roll = (from: number, to: number) => {
    random = (random * 1103515245 + 12345) % 2147483648;
    return from + (random % (to - from + 1));
  };
  const payee = (
    id: string,
    name: string,
    kind: MoneyKind,
    cat: string | null,
    printed = name.toUpperCase(),
  ) => {
    payees.push({ id, name, kind, category: cat, printed });
    return id;
  };
  const add = (
    date: string,
    who: string | null,
    rupees: number,
    account = 'bank',
    way: MoneyWay = 'out',
    extra: Partial<Tx> = {},
  ) => {
    if (date > TODAY) return;
    const p = payees.find((x) => x.id === who);
    txs.push({
      id: `t${++n}`,
      date,
      time: `${String(8 + (n % 13)).padStart(2, '0')}:${String((n * 17) % 60).padStart(2, '0')}`,
      payee: who,
      way,
      amount: Math.round(rupees * 100),
      account,
      only: null,
      note: '',
      printed: `UPI/${428100000000 + n}/${p?.printed ?? extra.name ?? 'TRANSFER'}`,
      statement: `s-${account}-${monthOf(date)}`,
      ...extra,
    });
  };

  payee('salary', 'Fernlight Labs', 'shop', null, 'FERNLIGHT LABS SALARY');
  payee('rent', 'Maple Residency', 'shop', 'home', 'MAPLE RESIDENCY RENT');
  payee('power', 'Bright Power', 'shop', 'home');
  payee('fibre', 'Skein Fibre', 'shop', 'home');
  payee('amma', 'Lata Raman', 'person', 'family');
  payee('dad', 'Mohan Raman', 'person', 'family');
  payee('market', 'Corner Market', 'shop', 'groceries');
  payee('basket', 'Green Basket', 'shop', 'groceries');
  payee('juniper', 'Cafe Juniper', 'shop', 'eating_out');
  payee('tiffin', 'Tiffin House', 'shop', 'eating_out');
  payee('metro', 'Metro Card', 'shop', 'travel');
  payee('cab', 'Citycab', 'shop', 'travel');
  payee('loom', 'Loom and Thread', 'shop', 'shopping');
  payee('cedar', 'Cedar Electronics', 'shop', 'shopping');
  payee('emi', 'Northway Loan', 'bank', 'loans', 'NORTHWAY LOAN EMI');
  payee('sip', 'Meridian Mutual Fund', 'bank', 'investments', 'MERIDIAN MF SIP');
  payee('charges', 'Harbour Bank charges', 'bank', 'other');
  const people: [string, string, number][] = [
    ['suresh', 'Suresh Pillai', 19500],
    ['kavya', 'Kavya Iyer', 14200],
    ['irfan', 'Irfan Shaikh', 11800],
    ['studio', 'Studio Ochre', 9600],
    ['neel', 'Neel Banerjee', 7400],
    ['farida', 'Farida Contractor', 5200],
    ['pranav', 'Pranav Kulkarni', 3400],
    ['nila', 'Nila Flowers', 2150],
  ];
  for (const [id, name] of people)
    payee(id, name, id === 'studio' || id === 'nila' ? 'shop' : 'person', null);
  payee('tea', 'Lakshmi Tea Stall', 'shop', null);
  payee('auto', 'Imran Auto', 'person', null);
  payee('fruit', 'Fruit Cart Selvi', 'person', null);
  payee('paan', 'Gupta Stores', 'shop', null);

  for (let m = FIRST; m <= NOW; m = shift(m, 1)) {
    const i = Number(m.slice(5));
    add(day(m, 1), 'salary', 182000 + (i % 4) * 2500, 'bank', 'in');
    add(day(m, 3), 'rent', 32000);
    add(day(m, 5), 'emi', m >= '2026-09' ? 20000 : 18500);
    add(day(m, 7), 'sip', 15000);
    add(day(m, 2), 'amma', 25000);
    add(day(m, 9), 'power', 1400 + roll(0, 900));
    add(day(m, 11), 'fibre', 1179);
    if (i % 3 === 0) add(day(m, 14), 'dad', 6000);
    for (const d of [4, 12, 19, 27])
      add(day(m, d), 'market', roll(380, 2100) + (m === NOW && d === 4 ? 0.5 : 0), 'card');
    add(day(m, 16), 'basket', roll(900, 2600), 'card');
    for (const d of [6, 13, 21])
      add(day(m, d), d === 13 ? 'tiffin' : 'juniper', roll(240, 1400), 'card');
    add(day(m, 8), 'metro', 1000);
    for (const d of [10, 23]) add(day(m, d), 'cab', roll(220, 780), 'card');
    add(day(m, 15), i % 2 ? 'loom' : 'cedar', roll(1600, 9800) + (i === 11 ? 14000 : 0), 'card');
    // The card bill, a transfer that counts nowhere.
    add(day(m, 20), null, 18000 + roll(0, 6000), 'bank', 'transfer', {
      name: 'Card bill, Harbour Card',
    });
    add(day(m, 18), 'market', roll(120, 200), 'card', 'refund');
  }
  // What nobody has placed, over the last six open months.
  people.forEach(([id, , total], k) => {
    const parts = 2 + (k % 3);
    for (let p = 0; p < parts; p++)
      add(
        day(shift('2026-11', -((p * 2 + k) % 6)), 5 + ((k * 3 + p * 7) % 20)),
        id,
        Math.round(total / parts),
      );
  });
  for (const m of ['2026-10', '2026-11', '2026-12']) {
    for (const d of [3, 17, 24]) {
      for (const [who, much] of [
        ['tea', 20],
        ['auto', 80],
        ['fruit', 120],
        ['paan', 45],
      ] as const)
        add(day(m, d), who, much);
    }
    for (const [who, much] of [
      ['tea', 30],
      ['auto', 110],
    ] as const)
      add(day(m, 17), who, much);
  }
  const noted = txs.find((t) => t.payee === 'cedar' && monthOf(t.date) === '2026-10');
  if (noted) noted.note = 'Headphones for Dad';
  if (options.placed)
    for (const p of payees) if (!p.category && p.id !== 'salary') p.category = 'friends';

  const stop = (
    id: string,
    kind: MoneyStop['row']['kind'],
    title: string,
    detail: string,
    more: Partial<MoneyStop> = {},
  ): MoneyStop => ({
    row: { id, kind, title, detail },
    wrong: false,
    trying: false,
    accounts: [],
    checks: [],
    transactions: 0,
    sample: [],
    ...more,
  });
  const sample = [
    { date: '2026-12-04', text: 'UPI/CORNER MARKET', amount: 64000, out: true },
    { date: '2026-12-09', text: 'UPI/CAFE JUNIPER', amount: 38500, out: true },
  ];
  const stops = [
    stop('st-pass', 'password', 'A statement needs a password', 'Harbour-Card-Dec.pdf'),
    stop(
      'st-acct',
      'account',
      'A statement is about a new account',
      'Quayside-Nov.pdf, 1 to 30 November',
      {
        accounts: [{ id: 'quay', name: 'Quayside Card', kind: 'card', ending: '4417' }],
        transactions: 14,
        sample,
      },
    ),
    stop(
      'st-figs',
      'figures',
      'A statement does not add up',
      'Northway-Nov.pdf, 1 to 30 November',
      {
        checks: [
          {
            name: 'Money out',
            printed: 4218000,
            read: 4093000,
            text: 'What the statement says left the account is more than its payments come to.',
          },
        ],
        transactions: 31,
        sample,
      },
    ),
  ].filter((s) => (options.stops ?? ['password', 'account', 'figures']).includes(s.row.kind));
  for (let n = 0; stops.length < (options.held ?? 0); n++) {
    const like = stops[n % 3]!;
    const id = `${like.row.id}-${n}`;
    stops.push({ ...like, row: { ...like.row, id, detail: `Harbour-${n + 1}.pdf` } });
  }

  const statements: MoneyStatement[] = [];
  for (let m = FIRST; m <= NOW; m = shift(m, 1))
    for (const a of ['bank', 'card']) {
      const count = txs.filter((t) => t.statement === `s-${a}-${m}`).length;
      if (!count) continue;
      const name = a === 'bank' ? 'Harbour-Bank' : 'Harbour-Card';
      statements.unshift({
        id: `s-${a}-${m}`,
        file: `${name}-${short(m)}-${m.slice(0, 4)}.pdf`,
        about: a === 'bank' ? 'Harbour Bank' : 'Harbour Card',
        from: day(m, 1),
        to: day(m, m === NOW ? 17 : 28),
        transactions: count,
        added: count,
        on: m === NOW ? '2026-12-19' : day(shift(m, 1), 3),
      });
    }

  const empty = !!options.empty;
  return {
    categories: CATEGORIES(),
    payees,
    txs: empty ? [] : txs,
    accounts: empty ? [] : ACCOUNTS(),
    stops: empty ? [] : stops,
    statements: empty ? [] : statements,
    passwords: empty
      ? []
      : [{ id: 'pw1', name: 'Harbour statements', opened: 'Harbour-Bank-Nov-2026.pdf' }],
    failed: options.failed ?? [],
    reading: { now: options.reading?.now ?? null, waiting: options.reading?.waiting ?? 0, done: 0 },
    reader: options.reader ?? { state: 'ready', reason: null },
    queue: [],
    trying: [],
  };
}

export function fakeMoney(options: FakeMoneyOptions = {}) {
  let state = seed(options);
  let tokens = 0;
  let extra = 100;
  /** The parts of files on their way. */
  const uploads = new Map<string, { name: string; parts: string[] }>();

  const invalid = (message: string) => ({ code: 'validation', message, details: null });
  const missing = () => ({ code: 'not_found', message: 'That is no longer there.', details: null });
  const payeeOf = (t: Tx) => state.payees.find((p) => p.id === t.payee);
  const categoryOf = (t: Tx): string | null =>
    t.way === 'out' || t.way === 'refund' ? (t.only ?? payeeOf(t)?.category ?? 'unsorted') : null;
  const counts = (id: string | null) => state.categories.find((c) => c.id === id)?.counts ?? true;
  const nameOfAccount = (id: string) => state.accounts.find((a) => a.id === id)!.name;
  const faceOf = (t: Tx): MoneyFace => {
    const p = payeeOf(t);
    return p
      ? { id: p.id, name: p.name, kind: p.kind }
      : { id: null, name: t.name ?? 'Transfer', kind: 'bank' };
  };
  const small = (t: Tx) =>
    t.way === 'out' && t.amount <= 20000 && !!t.payee && !payeeOf(t)!.category && !t.only;
  const newest = (a: Tx, b: Tx) =>
    a.date === b.date ? Number(b.id.slice(1)) - Number(a.id.slice(1)) : b.date < a.date ? -1 : 1;
  const monthlyIds = () =>
    ['rent', 'emi', 'amma', 'sip', 'power', 'fibre', 'metro'].filter((id) =>
      state.txs.some((t) => t.payee === id),
    );
  const row = (t: Tx): MoneyRow => ({
    id: t.id,
    date: t.date,
    face: faceOf(t),
    way: t.way,
    amount: t.amount,
    category: categoryOf(t),
    account: nameOfAccount(t.account),
    small: small(t),
    monthly: monthlyIds().includes(t.payee ?? ''),
    note: !!t.note,
  });

  const inMonth = (month: string) => state.txs.filter((t) => monthOf(t.date) === month);
  const stateOf = (month: string): MoneyMonthState =>
    !inMonth(month).length ? 'none' : month >= NOW ? 'partly' : 'open';
  /** Net of refunds. */
  const net = (list: Tx[]) =>
    sum(list.filter((t) => t.way === 'out')) - sum(list.filter((t) => t.way === 'refund'));
  const inCategory = (month: string, id: string) =>
    inMonth(month).filter((t) => categoryOf(t) === id);
  const spent = (month: string) =>
    state.categories.filter((c) => c.counts).reduce((n, c) => n + net(inCategory(month, c.id)), 0);
  const moneyIn = (month: string) => sum(inMonth(month).filter((t) => t.way === 'in'));
  const openBefore = (month: string) => {
    const list: string[] = [];
    for (let m = shift(month, -1); m >= FIRST && list.length < 6; m = shift(m, -1))
      if (stateOf(m) === 'open') list.push(m);
    return list;
  };
  const usualOf = (month: string, of: (m: string) => number) => {
    const before = openBefore(month);
    return before.length < 3
      ? null
      : Math.round(before.reduce((n, m) => n + of(m), 0) / before.length / 100) * 100;
  };
  const column = (month: string, amount: number): MoneyColumn => ({
    month,
    amount,
    state: stateOf(month),
  });

  function monthView(month: string, until: string): MoneyMonth {
    const open = stateOf(month) === 'open';
    const share = (c: MoneyCategory, columns: boolean): MoneyShare => {
      const amount = net(inCategory(month, c.id));
      const usual = open ? usualOf(month, (m) => net(inCategory(m, c.id))) : null;
      return {
        category: c.id,
        amount,
        payments: inCategory(month, c.id).filter((t) => t.way === 'out').length,
        change: usual === null ? null : amount - usual,
        columns: columns ? span(until).map((m) => column(m, net(inCategory(m, c.id)))) : [],
      };
    };
    const categories = state.categories
      .filter((c) => c.counts)
      .map((c) => share(c, false))
      .filter((s) => s.amount !== 0)
      .sort((a, b) => b.amount - a.amount);
    const usual = open ? usualOf(month, spent) : null;
    const change = usual === null ? null : spent(month) - usual;
    let sentence = 'A usual month shows after three months of statements.';
    if (!open) sentence = 'So far this month. Not compared until it is all in.';
    else if (change !== null) {
      const top = [...categories].sort(
        (a, b) => ((b.change ?? 0) - (a.change ?? 0)) * Math.sign(change),
      )[0];
      const name = state.categories.find((c) => c.id === top?.category)?.name;
      sentence =
        Math.abs(change) < 10000
          ? 'About the same as a usual month.'
          : `${inr(Math.abs(change))} ${change > 0 ? 'more' : 'less'} than usual${name ? `, mostly ${name}` : ''}.`;
    }
    const monthly = monthlyRows(month);
    return {
      month,
      state: stateOf(month),
      cover: month >= NOW ? 'Cards up to 17 December' : null,
      spent: spent(month),
      change,
      sentence,
      categories,
      beside: state.categories.filter((c) => !c.counts).map((c) => share(c, true)),
      moneyIn: moneyIn(month),
      moneyInColumns: span(until).map((m) => column(m, moneyIn(m))),
      transactions: inMonth(month).length,
      largest: inMonth(month)
        .filter((t) => t.way === 'out' && counts(categoryOf(t)))
        .sort((a, b) => b.amount - a.amount)
        .slice(0, 5)
        .map(row),
      monthly: monthly
        .map((r) => ({
          face: r.face,
          category: r.category,
          amount: r.amount,
          seen: inMonth(month).some((t) => t.payee === r.face.id),
        }))
        .sort((a, b) => Number(b.seen) - Number(a.seen) || b.amount - a.amount)
        .slice(0, 5),
      monthlyOf: monthly.length,
      monthlySeen: monthly.filter((r) => inMonth(month).some((t) => t.payee === r.face.id)).length,
    };
  }

  function monthlyRows(shown: string) {
    return monthlyIds()
      .map((id) => {
        const list = state.txs.filter((t) => t.payee === id && t.way === 'out').sort(newest);
        const latest = list[0]!;
        const before = list.find((t) => t.amount !== latest.amount);
        const since = list.filter((t) => t.amount === latest.amount).at(-1)!;
        const varies = list[1] && list[1].amount !== latest.amount;
        const first = monthOf(list.at(-1)!.date);
        return {
          face: faceOf(latest),
          category: payeeOf(latest)!.category,
          amount: latest.amount,
          day: `Around the ${ordinal(Number(latest.date.slice(8)))}`,
          note: varies
            ? 'Amount varies'
            : before
              ? `${inr(Math.abs(latest.amount - before.amount))} ${latest.amount > before.amount ? 'more' : 'less'} since ${short(monthOf(since.date))}`
              : null,
          dots: span(shown >= NOW ? NOW : shift(shown, 1)).map((m) =>
            list.some((t) => monthOf(t.date) === m)
              ? ('seen' as const)
              : m < first
                ? ('before' as const)
                : stateOf(m) === 'open'
                  ? ('missed' as const)
                  : ('unknown' as const),
          ),
        };
      })
      .sort((a, b) => b.amount - a.amount);
  }

  const latestOpen = () => shift(NOW, -1);
  function whoNames() {
    const from = shift(latestOpen(), -5);
    return state.payees
      .filter((p) => !p.category && p.id !== 'salary')
      .map((p) => {
        const list = state.txs
          .filter(
            (t) =>
              t.payee === p.id &&
              t.way === 'out' &&
              !t.only &&
              monthOf(t.date) >= from &&
              monthOf(t.date) <= latestOpen(),
          )
          .sort(newest);
        return { p, list, total: sum(list) };
      })
      .filter((x) => x.total >= 100000)
      .sort((a, b) => b.total - a.total)
      .slice(0, 10);
  }

  function reading() {
    return { ...state.reading, failed: state.failed };
  }

  function overview(input: MoneyOverviewInput): MoneyOverview {
    const empty = !state.txs.length;
    const until = input.until ?? NOW;
    const month = input.month ?? latestOpen();
    const months = [...new Set(state.txs.map((t) => monthOf(t.date)))].sort().reverse();
    const who = whoNames();
    const columns = span(until).map((m) => ({
      month: m,
      state: stateOf(m),
      spent: spent(m),
      parts: state.categories
        .filter((c) => c.counts)
        .map((c) => ({ category: c.id, amount: net(inCategory(m, c.id)) }))
        .filter((p) => p.amount > 0),
      usual: stateOf(m) === 'open' ? usualOf(m, spent) : null,
    }));
    return {
      reader: state.reader,
      empty,
      reading: reading(),
      stops: state.stops.map((s) => s.row),
      categories: state.categories,
      accounts: state.accounts.map((a) => ({ id: a.id, name: a.name, kind: a.kind })),
      month: empty ? null : monthView(month, until),
      columns: empty ? [] : columns,
      earlier: !empty && months.at(-1)! < columns[0]!.month ? shift(until, -12) : null,
      later: until < NOW ? shift(until, 12) : null,
      months,
      who: {
        count: who.length,
        total: who.reduce((n, x) => n + x.total, 0),
        faces: who.slice(0, 4).map((x) => faceOf(x.list[0]!)),
      },
    };
  }

  function transactions(input: MoneyListInput): MoneyList {
    const words = input.search?.toLowerCase();
    const found = state.txs
      .filter((t) => {
        if (input.month && monthOf(t.date) !== input.month) return false;
        if (input.category && categoryOf(t) !== input.category) return false;
        if (input.account && t.account !== input.account) return false;
        if (input.payee && t.payee !== input.payee) return false;
        if (input.direction === 'in' && t.way !== 'in') return false;
        if (input.direction === 'out' && t.way !== 'out' && t.way !== 'refund') return false;
        if (!words) return true;
        const cat = state.categories.find((c) => c.id === categoryOf(t))?.name ?? '';
        const text = `${faceOf(t).name} ${t.note} ${nameOfAccount(t.account)} ${cat} ${t.printed} ${t.amount / 100}`;
        return text.toLowerCase().includes(words);
      })
      .sort(newest);
    const size = options.page ?? 100;
    const dates = [...new Set(found.map((t) => t.date))];
    let start = input.after ? dates.indexOf(input.after) + 1 : 0;
    const days: MoneyList['days'] = [];
    let taken = 0;
    for (; start < dates.length && taken < size; start++) {
      const list = found.filter((t) => t.date === dates[start]);
      taken += list.length;
      days.push({
        date: dates[start]!,
        out: net(list),
        moneyIn: sum(list.filter((t) => t.way === 'in')),
        rows: list.map(row),
      });
    }
    return {
      count: found.length,
      out: net(found),
      moneyIn: sum(found.filter((t) => t.way === 'in')),
      days,
      next: start < dates.length ? days.at(-1)!.date : null,
    };
  }

  function payee(id: string): MoneyPayee {
    const p = state.payees.find((x) => x.id === id);
    if (!p) throw missing();
    const list = state.txs.filter((t) => t.payee === id).sort(newest);
    const out = list.filter((t) => t.way === 'out');
    const monthly = monthlyRows(latestOpen()).find((r) => r.face.id === id);
    return {
      face: { id: p.id, name: p.name, kind: p.kind },
      was:
        p.name.toUpperCase() === p.printed || p.printed.startsWith(p.name.toUpperCase())
          ? null
          : p.printed,
      category: p.category ?? 'unsorted',
      placed: !!p.category,
      paid: net(list),
      received: sum(list.filter((t) => t.way === 'in')),
      payments: list.length,
      entries: list.length,
      monthly: monthly ? `Every month, ${monthly.day.toLowerCase()}` : null,
      columns: span(NOW).map((m) =>
        column(
          m,
          out.length
            ? net(list.filter((t) => monthOf(t.date) === m))
            : sum(list.filter((t) => monthOf(t.date) === m)),
        ),
      ),
      latest: list.slice(0, 30).map(row),
    };
  }

  const find = (id: string) => {
    const t = state.txs.find((x) => x.id === id);
    if (!t) throw missing();
    return t;
  };
  function transaction(id: string): MoneyTransaction {
    const t = find(id);
    const a = state.accounts.find((x) => x.id === t.account)!;
    return {
      row: row(t),
      account: `${a.name}, ending ${a.ending}`,
      time: t.time,
      note: t.note,
      printed: [
        {
          from: state.statements.find((s) => s.id === t.statement)?.file ?? 'Harbour-Bank.pdf',
          text: t.printed,
        },
      ],
      transfer: t.way === 'transfer' ? 'To Harbour Card' : null,
      canUnlink: t.way === 'transfer',
      onlyThis: !!t.only,
      payee: t.payee && t.way !== 'loan' ? payee(t.payee) : null,
    };
  }

  function monthly(): MoneyMonthly {
    const month = latestOpen();
    const rows = monthlyRows(month);
    const group = (r: (typeof rows)[number]) =>
      !counts(r.category) ? 0 : r.category === 'home' ? 1 : r.face.kind === 'person' ? 2 : 3;
    const names = ['Loans and investments', 'Home and bills', 'People', 'Other'];
    return {
      month,
      total: sum(rows),
      seen: rows.filter((r) => inMonth(month).some((t) => t.payee === r.face.id)).length,
      of: rows.length,
      months: span(NOW),
      groups: names
        .map((name, i) => {
          const list = rows.filter((r) => group(r) === i);
          return { name, total: sum(list), rows: list };
        })
        .filter((g) => g.rows.length),
    };
  }

  const who = (): MoneyWho => ({
    names: whoNames().map(({ p, list, total }) => ({
      face: { id: p.id, name: p.name, kind: p.kind },
      total,
      payments: list.length,
      entries: list.length,
      since: monthOf(list.at(-1)!.date),
      latest: list.slice(0, 3).map((t, i) => ({
        date: t.date,
        account: nameOfAccount(t.account),
        amount: t.amount,
        message: i === 0 && p.id === 'suresh' ? 'advance for the kitchen shelves' : null,
      })),
    })),
  });

  function holdings(): MoneyHoldings {
    return {
      reader: state.reader,
      accounts: state.accounts.map((a) => {
        const list = state.txs.filter((t) => t.account === a.id).sort(newest);
        return {
          ...a,
          transactions: list.length,
          from: list.at(-1)?.date ?? null,
          to: list[0]?.date ?? null,
          gap: a.id === 'north' ? 'Nothing for March 2026' : null,
        };
      }),
      statements: state.statements,
      passwords: state.passwords,
      categories: state.categories.map((c) => ({
        category: c,
        payees: state.payees.filter((p) => p.category === c.id).length,
        transactions: state.txs.filter((t) => categoryOf(t) === c.id).length,
      })),
    };
  }

  type Done = { message: string; token: string; undo?: () => void };
  /** One change, which Undo takes back whole. */
  function change(run: () => string): Done {
    const before = structuredClone(state);
    const message = run();
    return {
      message,
      token: `money:${++tokens}`,
      undo: () => {
        state = before;
      },
    };
  }
  const quiet = (): Done => ({ message: '', token: '' });
  const nameOf = (id: string) => state.categories.find((c) => c.id === id)?.name ?? 'Not sorted';
  const taken = (id: string, name: string) =>
    state.categories.some((c) => c.id !== id && c.name.toLowerCase() === name.toLowerCase());
  const plural = (n: number) => `${n} ${n === 1 ? 'payment' : 'payments'}`;

  /** A held statement is counted or dropped. */
  function solve(id: string, message: string) {
    return change(() => {
      const stop = state.stops.find((s) => s.row.id === id);
      if (!stop) throw missing();
      state.stops = state.stops.filter((s) => s !== stop);
      return message;
    });
  }

  function addFile(input: {
    upload: string;
    name: string;
    part: number;
    parts: number;
    data: string;
  }): Done {
    if (input.data.length > 700_000) throw invalid('That part is too large.');
    if (
      state.statements.some((s) => s.file === input.name) ||
      state.queue.includes(input.name) ||
      state.reading.now === input.name
    ) {
      const on = state.statements.find((s) => s.file === input.name)?.on ?? TODAY;
      throw invalid(
        `You already added this file, on ${Number(on.slice(8))} ${NAMES[Number(on.slice(5, 7)) - 1]}.`,
      );
    }
    const held = uploads.get(input.upload) ?? { name: input.name, parts: [] };
    held.parts[input.part] = input.data;
    uploads.set(input.upload, held);
    if (held.parts.filter((p) => p !== undefined).length === input.parts) {
      uploads.delete(input.upload);
      if (state.reading.now) {
        state.queue.push(input.name);
        state.reading.waiting++;
      } else state.reading.now = input.name;
    }
    return quiet();
  }

  return {
    /** The file being read is done, and the next starts. A `name` with "not" fails. */
    finishReading() {
      // A locked file being tried answers first.
      const tried = state.trying.shift();
      if (tried) {
        const { stop, at, password, keep } = tried;
        state.reading.waiting = Math.max(0, state.reading.waiting - 1);
        if (password !== 'open sesame') state.stops.splice(at, 0, { ...stop, wrong: true });
        else {
          const file = stop.row.detail.split(',')[0]!;
          state.statements.unshift({
            id: stop.row.id,
            file,
            about: 'Harbour Card',
            from: day(NOW, 1),
            to: day(NOW, 24),
            transactions: 3,
            added: 3,
            on: TODAY,
          });
          if (keep) state.passwords.push({ id: `pw${++extra}`, name: file, opened: file });
        }
        return;
      }
      const name = state.reading.now;
      if (!name) return;
      if (/not/i.test(name))
        state.failed.push({ id: `f${++extra}`, file: name, reason: 'This is not a statement.' });
      else {
        state.reading.done++;
        state.statements.unshift({
          id: `s-new-${++extra}`,
          file: name,
          about: 'Harbour Bank',
          from: day(NOW, 1),
          to: day(NOW, 24),
          transactions: 3,
          added: 3,
          on: TODAY,
        });
      }
      state.reading.now = state.queue.shift() ?? null;
      state.reading.waiting = state.queue.length;
      if (!state.reading.now) state.reading.done = 0;
    },
    setReader(reader: MoneyReader) {
      state.reader = reader;
    },
    /** The paise a month's spending comes to, to check what is shown against. */
    spent: (month: string) => spent(month),
    query(name: string, input: unknown): unknown {
      const p = (input ?? {}) as Record<string, string>;
      const answers: Record<string, () => unknown> = {
        overview: () => overview(p),
        transactions: () => transactions(p as MoneyListInput),
        transaction: () => transaction(p.id!),
        payee: () => payee(p.id!),
        monthly,
        who,
        stop: () => {
          const tried = state.trying.find((t) => t.stop.row.id === p.id);
          if (tried) return { ...tried.stop, wrong: false, trying: true };
          const stop = state.stops.find((s) => s.row.id === p.id);
          if (!stop) throw missing();
          return stop;
        },
        holdings,
      };
      if (!answers[name]) throw { code: 'not_found', message: `No query ${name}.`, details: null };
      return structuredClone(answers[name]());
    },
    act(name: string, input: unknown): Done {
      // biome-ignore lint/suspicious/noExplicitAny: each action reads its own shape.
      const p = input as any;
      switch (name) {
        case 'add_file':
          return addFile(p);
        case 'set_up_again':
          state.reader = { state: 'setting_up', reason: null };
          return quiet();
        case 'password':
          // As the engine does it: taken at once, and tried by the reader a moment later.
          return change(() => {
            const stop = state.stops.find((x) => x.row.id === p.id);
            if (!stop) throw missing();
            const at = state.stops.indexOf(stop);
            state.stops.splice(at, 1);
            state.trying.push({ stop, at, password: p.password, keep: p.keep });
            state.reading.waiting++;
            return 'Reading it.';
          });
        case 'accept_account':
          return change(() => {
            for (const a of p.accounts)
              if (!a.same)
                state.accounts.push({ id: a.id, name: a.name, kind: a.kind, ending: '4417' });
            state.stops = state.stops.filter((s) => s.row.id !== p.id);
            return `${p.accounts[0].name} added.`;
          });
        case 'count_anyway':
          return solve(p.id, 'Statement counted.');
        case 'leave_out':
          if (state.failed.some((f) => f.id === p.id))
            return change(() => {
              state.failed = state.failed.filter((f) => f.id !== p.id);
              return 'Dismissed.';
            });
          return solve(p.id, 'Statement left out.');
        case 'categorise':
          return change(() => {
            const list = (p.ids as string[]).map(find);
            for (const t of list) {
              const who = payeeOf(t);
              if (p.payee && who) {
                who.category = p.category;
                for (const other of state.txs) if (other.payee === who.id) other.only = null;
              } else t.only = p.category;
            }
            const first = payeeOf(list[0]!);
            if (p.payee && first) return `${first.name} is now in ${nameOf(p.category)}.`;
            return list.length === 1
              ? `This payment is now in ${nameOf(p.category)}.`
              : `${plural(list.length)} moved to ${nameOf(p.category)}.`;
          });
        case 'place':
          return change(() => {
            const who = state.payees.find((x) => x.id === p.id);
            if (!who) throw missing();
            who.category = p.category;
            return `${who.name} is now in ${nameOf(p.category)}.`;
          });
        case 'rename_payee':
          return change(() => {
            const who = state.payees.find((x) => x.id === p.id)!;
            const own = who.printed.toLowerCase().replace(/\b\w/g, (c) => c.toUpperCase());
            who.name = p.name || own;
            return `Renamed to ${who.name}.`;
          });
        case 'note':
          return change(() => {
            find(p.id).note = p.text;
            return p.text ? 'Note saved.' : 'Note removed.';
          });
        case 'not_transfer':
          return change(() => {
            find(p.id).way = 'out';
            return 'Now counted as a payment.';
          });
        case 'category_save':
          if (!p.name.trim()) throw invalid('Give it a name.');
          if (taken(p.id, p.name)) throw invalid('That name is taken.');
          return change(() => {
            const next = category(p.id, p.name, p.colour, p.icon, p.counts);
            if (p.new) state.categories.splice(-1, 0, next);
            else state.categories = state.categories.map((c) => (c.id === p.id ? next : c));
            return p.new ? `${p.name} added.` : 'Category saved.';
          });
        case 'category_remove':
          return change(() => {
            const gone = nameOf(p.id);
            state.categories = state.categories.filter((c) => c.id !== p.id);
            const to = p.to === 'unsorted' ? null : p.to;
            for (const who of state.payees) if (who.category === p.id) who.category = to;
            for (const t of state.txs) if (t.only === p.id) t.only = p.to;
            return `${gone} removed.`;
          });
        case 'rename_account':
          return change(() => {
            state.accounts.find((a) => a.id === p.id)!.name = p.name;
            return `Renamed to ${p.name}.`;
          });
        case 'password_save':
          return change(() => {
            state.passwords.push({ id: `pw${++extra}`, name: p.name, opened: null });
            return 'Password saved.';
          });
        case 'password_remove':
          return change(() => {
            state.passwords = state.passwords.filter((x) => x.id !== p.id);
            return 'Password removed.';
          });
        case 'statement_remove':
          return change(() => {
            const s = state.statements.find((x) => x.id === p.id)!;
            state.statements = state.statements.filter((x) => x !== s);
            state.txs = state.txs.filter((t) => t.statement !== p.id);
            return `${s.file} removed.`;
          });
        default:
          throw invalid(`No action ${name}.`);
      }
    },
    figure() {
      const month = latestOpen();
      if (!state.txs.length)
        return { value: '₹0', unit: 'spent', detail: 'No statements yet', bar: null, link: null };
      const view = monthView(month, NOW);
      const top = view.categories.slice(0, 4);
      return {
        value: inr(view.spent).replace(/\.\d+$/, ''),
        unit: `spent in ${NAMES[Number(month.slice(5)) - 1]}`,
        detail: view.sentence,
        bar: {
          segments: top.map((s) => ({
            label: nameOf(s.category),
            value: s.amount,
            display: inr(s.amount).replace(/\.\d+$/, ''),
            colour: state.categories.find((c) => c.id === s.category)!.colour,
          })),
          total: view.spent,
        },
        link: null,
      };
    },
    waiting() {
      const actions = { password: 'Enter password', account: 'Look', figures: 'See figures' };
      return state.stops.map((s) => ({
        item: { module: 'money', id: `stop:${s.row.id}` },
        title: s.row.title,
        subtitle: s.row.detail,
        since: '1 h',
        action: actions[s.row.kind],
        quickAct: null,
      }));
    },
  };
}
export type FakeMoney = ReturnType<typeof fakeMoney>;
