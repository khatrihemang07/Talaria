/**
 * The fake engine's Transactions: one ledger of invented payments, from which every sum is worked
 * out, so that it stays right after a change and after Undo.
 */
import type {
  MoneyAcceptAccount,
  MoneyAccountInput,
  MoneyAccountKind,
  MoneyAccountPage,
  MoneyAnalysis,
  MoneyAnalysisInput,
  MoneyBalance,
  MoneyBalances,
  MoneyCategory,
  MoneyColumn,
  MoneyCompared,
  MoneyDayBalance,
  MoneyFace,
  MoneyFlow,
  MoneyGroupName,
  MoneyGuessing,
  MoneyHolding,
  MoneyHoldings,
  MoneyKind,
  MoneyList,
  MoneyListInput,
  MoneyMail,
  MoneyMember,
  MoneyMonthly,
  MoneyMonthState,
  MoneyOverview,
  MoneyPace,
  MoneyPayee,
  MoneyPeriodKind,
  MoneyPoint,
  MoneyReader,
  MoneyRow,
  MoneySender,
  MoneySpan,
  MoneyStatement,
  MoneyStop,
  MoneyTold,
  MoneyTransaction,
  MoneyWay,
  MoneyWho,
} from '../modules/money/types';

/**
 * Always here, unless `empty`: Harbour Bank, Northway Bank (no payments, nothing for March 2026)
 * and Northway Loan, and the group `gharbour`, "Harbour Credit Cards": `acard` on its own bill,
 * `agold` and `aplat` on one (₹500 and ₹300 a month), and `aclassic`, silent since September 2025.
 */
export type FakeMoneyOptions = {
  /** Nothing has been added. */
  empty?: boolean;
  reader?: MoneyReader;
  /** Which statements are held back. All three unless said. */
  stops?: ('password' | 'account' | 'figures' | 'phonepe')[];
  /** This many statements held back, the kinds taking turns. */
  held?: number;
  /** How "Get statements from Mail" stands. Off unless said. */
  mail?: {
    allowed?: boolean;
    /** What a look found: nothing, a few senders or many. None looked for yet unless said. */
    found?: 'none' | 'some' | 'many';
    trouble?: string;
    /** A check for new statements is under way. */
    checking?: boolean;
    /** A search for new senders is under way: all the mail, or only what is new. */
    searching?: 'whole' | 'short';
    /** How the last full search ended. */
    searched?: { found: number; late?: boolean };
    /** One more sender, found by itself since. */
    arrived?: boolean;
  };
  /** What a change sets off stays undone until `settle` is called. */
  slow?: boolean;
  /** A file being read, and how many after it. */
  reading?: { now: string; waiting: number };
  failed?: { id: string; file: string; reason: string }[];
  /** Nobody is left to place. */
  placed?: boolean;
  /** So many more shops nobody has placed, paid once each. */
  unplaced?: number;
  /** Rows to a page of the list. */
  page?: number;
  /** Northway's two cards on one bill, which make the group `gnorth`. */
  shared?: boolean;
  /** A savings account whose statements stopped long ago. */
  old?: boolean;
  /** No statement says what any account held or owed. */
  untold?: boolean;
  /** Northway Bank's statements stop on the 17th of the month still running. */
  late?: boolean;
  /** A purchase paid in three instalments, from August to November. */
  instalments?: boolean;
  /** Payments over several card bills with part of them still waiting for a statement. */
  cardBills?: boolean;
  /**
   * PhonePe's export has been added: a payment from Harbour Card that no statement covers yet,
   * one that its statement does not list, "Quayside Wallet" that no statement
   * tells of, and the label HARBOUR R waiting for an account.
   */
  phonepe?: boolean;
  /** Harbour Card has been paid more than it was owed. */
  credit?: boolean;
  /** AI guessed the category of these payees, by their id. */
  guesses?: Record<string, string>;
  /** What AI was less sure of, by their id: offered, never applied. */
  suggestions?: Record<string, string>;
  /** How "Guess categories with AI" stands; off and quiet where not said. */
  guessing?: Partial<MoneyGuessing>;
};

type Payee = {
  id: string;
  name: string;
  printed: string;
  kind: MoneyKind;
  category: string | null;
  /** The category is AI's guess. */
  guessed?: boolean;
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
  instalment?: MoneyRow['instalment'];
  /** The purchase and its instalments share this. */
  plan?: string;
  /** The part of a card payment that no card statement shows yet. */
  waiting?: number;
  /** The credit that turned the purchase into instalments. */
  credit?: boolean;
  /** The card's side of this payment, listed only in the card's own list. */
  paidBy?: string;
  /** What tells of it, where no statement does. */
  told?: MoneyTold;
};
type State = {
  categories: MoneyCategory[];
  payees: Payee[];
  txs: Tx[];
  accounts: {
    id: string;
    name: string;
    kind: MoneyAccountKind;
    ending: string;
  }[];
  /** The names the user gave groups. */
  groups: Record<string, string>;
  stops: MoneyStop[];
  statements: MoneyStatement[];
  passwords: { id: string; name: string; opened: string | null }[];
  failed: { id: string; file: string; reason: string }[];
  reading: { now: string | null; waiting: number; done: number };
  reader: MoneyReader;
  queue: string[];
  mail: MoneyMail;
  /** A password typed, being tried: out of the list until then, its place kept. */
  trying: {
    stop: MoneyStop;
    at: number;
    password: string;
    keep: boolean;
    token: string;
  }[];
};

export const TODAY = '2026-12-26';

/** Every fixed title and sentence, as written in crates/modules/money/src: see the test. */
export const SAID = {
  filed: 'Filed under {category}.',
  categoryChanged: 'Category changed',
  payments: '{n} payments',
  placed: '{name} is in {category}.',
  sorted: 'Payee sorted',
  renamed: 'Renamed.',
  payeeRenamed: 'Payee renamed',
  noteSaved: 'Note saved',
  noteRemoved: 'Note removed',
  countsNow: 'It counts now.',
  notTransfer: 'Marked as not a transfer',
  categoryAdded: 'Category added',
  nameCategory: 'Give the category a name.',
  categoryName: 'There is a category of that name.',
  cannotChange: 'That category cannot be changed.',
  categoryRemoved: 'Category removed',
  whereTo: 'Say where its payments go.',
  choose: 'Choose a category.',
  accountRenamed: 'Account renamed',
  nameAccount: 'Give the account a name.',
  accountName: 'There is an account of that name.',
  groupRenamed: 'Group renamed',
  noGroup: 'That group is not here any more.',
  passwordSaved: 'Password saved',
  nameAndPassword: 'Give a name and the password.',
  alreadySaved: 'That password is already saved.',
  passwordRemoved: 'Password removed',
  reading: 'Reading it.',
  passwordEntered: 'Password entered',
  forFile: 'For {}',
  typePassword: "Type the file's password.",
  didNotOpen: 'Password did not open it',
  accountAdded: 'Account added',
  whichIs: 'Say which each account is.',
  otherKind: 'That account is of another kind.',
  counted: 'Counted.',
  countedAnyway: 'Statement counted anyway',
  statementCounted: 'Statement counted',
  dismissed: 'Dismissed.',
  fileDismissed: 'File dismissed',
  leftOut: 'Left out.',
  statementLeftOut: 'Statement left out',
  notWaiting: 'That statement is not waiting.',
  statementRemoved: 'Statement removed',
  notRead: 'A file was not read',
  settingUp: 'Setting it up.',
  setUpAgain: 'Reader set up again',
  noSetUp: 'The reader does not need setting up.',
  undone: 'Undone.',
  later: 'This was changed again since. Undo the later change first.',
  noUndo: 'That can no longer be undone.',
  noTransaction: 'That transaction is not here any more.',
  noPayee: 'That payee is not here any more.',
  noStop: 'That statement no longer waits.',
  noStatement: 'That statement is not here any more.',
  noAccount: 'That account is not here any more.',
  noPassword: 'That password is not here any more.',
  alreadyAdded: 'That file was already added, on {}.',
  soFar: 'So far. ',
  usualAfter: '{so_far}A usual month shows after three months.',
  aboutSame: 'About the same as usual{by}.',
  figureAfter: 'A usual month shows after three months',
  figureSame: 'About the same as usual',
  everythingElse: 'Everything else',
  needsPassword: 'A statement needs a password',
  mailFirst: 'Turn on Get statements from Mail first.',
  sameTime: 'It already goes back that far. Choose another time.',
  alreadyOff: 'That sender is already off.',
  noSender: 'That sender is not here any more.',
  firstAndLast: 'Choose the first and last day.',
  firstAfterLast: 'The first day is after the last.',
  tenYears: 'Choose ten years or less.',
  noSuchAccount: 'That account is not here.',
  senderOn: 'Sender turned on',
  senderOff: 'Sender turned off',
  senderTime: "Sender's time changed",
  fromMail: 'Statements from Mail',
  notAddUp: 'A statement does not add up',
  newAccountEnding: 'A new account: ending {ending}',
  newAccount: 'A new account',
} as const;
const fill = (words: string, ...with_: string[]) => {
  let n = 0;
  return words.replace(/\{[^}]*\}/g, () => with_[n++] ?? '');
};
const sender = (
  address: string,
  name: string,
  mails: number,
  subject: string,
  more: Partial<MoneySender> = {},
): MoneySender => ({
  address,
  name,
  state: 'new',
  arrived: false,
  back: 'twelve',
  mails,
  from: '2024-01-05',
  to: '2026-12-02',
  latest: more.to ?? '2026-12-02',
  subject,
  withoutFile: 0,
  fetched: 0,
  left: 0,
  ...more,
});
/** One found by itself after the senders were looked for. */
const arrival = (): MoneySender =>
  sender('alerts@quayside.example', 'Quayside', 1, 'Your account statement', {
    arrived: true,
    from: '2026-12-24',
    to: '2026-12-24',
  });
function senders(found: 'none' | 'some' | 'many'): MoneySender[] {
  if (found === 'none') return [];
  const some = [
    sender('statements@harbourbank.example', 'Harbour Bank', 36, 'Your statement for November'),
    sender('cards@harbourbank.example', 'Harbour Cards', 24, 'Card statement XXXX5310', {
      withoutFile: 5,
    }),
    sender('no-reply@northway.example', 'Northway', 11, 'Account statement'),
  ];
  if (found === 'some') return some;
  return [
    ...some,
    ...Array.from({ length: 9 }, (_, i) =>
      sender(`estatement${i + 1}@lender${i + 1}.example`, `Lender ${i + 1}`, 10 - i, 'Statement'),
    ),
    sender('notice@pay.example', 'Pay', 74, 'Your credit card bill payment was successful', {
      withoutFile: 74,
    }),
  ];
}

/** One line of Activity, as the engine would write it. */
export type Written = {
  title: string;
  detail: string;
  item: string | null;
  token: string | null;
  failed?: boolean;
};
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
): MoneyCategory => ({ id, name, colour, icon, counts, parent: null });

const CATEGORIES = () => [
  category('family', 'Family', 'orange', 'heart'),
  category('home', 'Home and bills', 'blue', 'house'),
  category('groceries', 'Groceries', 'green', 'basket'),
  category('eating_out', 'Eating out', 'gold', 'fork'),
  category('travel', 'Travel and transport', 'teal', 'train'),
  category('shopping', 'Shopping', 'pink', 'bag'),
  category('friends', 'Friends and others', 'violet', 'people'),
  category('loans', 'Loans', 'red', 'bank'),
  category('investments', 'Investments', 'indigo', 'rising'),
  category('other', 'Other', 'grey', 'dots'),
  category('unsorted', 'Not sorted', 'grey', 'question'),
];

const account = (id: string, name: string, kind: MoneyAccountKind, ending: string) => ({
  id,
  name,
  kind,
  ending,
});
function accountsOf(options: FakeMoneyOptions): State['accounts'] {
  const northway = options.shared || options.cardBills;
  return [
    account('abank', 'Harbour Bank', 'bank', '4021'),
    account('anorth', 'Northway Bank', 'bank', '8874'),
    ...(options.old ? [account('aold', 'Quayside Savings', 'bank', '1188')] : []),
    account('acard', 'Harbour Card', 'card', '5310'),
    account('aclassic', 'Harbour Classic', 'card', '1120'),
    account('agold', 'Harbour Gold', 'card', '7702'),
    account('aplat', 'Harbour Platinum', 'card', '9914'),
    ...(northway
      ? [
          account('acrupay', 'Northway RuPay', 'card', '6619'),
          account('acsig', 'Northway Signature', 'card', '6602'),
        ]
      : []),
    account('aloan', 'Northway Loan', 'loan', '2290'),
    ...(options.phonepe ? [account('awallet', 'Quayside Wallet', 'bank', '')] : []),
  ];
}
/** Accounts of one bank and kind, where there are two or more. */
const GROUPS = [
  {
    id: 'gharbour',
    name: 'Harbour Credit Cards',
    accounts: ['acard', 'aclassic', 'agold', 'aplat'],
  },
  {
    id: 'gnorth',
    name: 'Northway Credit Cards',
    accounts: ['acrupay', 'acsig'],
  },
];

/**
 * Where each account's balance starts. Northway Bank has no payments of its own, and its
 * statements begin later than the others'; the loan falls by the same sum every month.
 */
const OPENED: Record<string, { paise: number; from: string }> = {
  abank: { paise: 150_000_00, from: `${FIRST}-01` },
  acard: { paise: 0, from: `${FIRST}-01` },
  anorth: { paise: 93_000_00, from: '2026-01-01' },
  aloan: { paise: 15_00_000_00, from: `${FIRST}-01` },
  acsig: { paise: 0, from: `${FIRST}-01` },
  acrupay: { paise: 0, from: `${FIRST}-01` },
  aold: { paise: 30_000_00, from: `${FIRST}-01` },
  agold: { paise: 0, from: `${FIRST}-01` },
  aplat: { paise: 0, from: `${FIRST}-01` },
  aclassic: { paise: 0, from: `${FIRST}-01` },
  // Only PhonePe tells of it: from nothing, as far back as its first payment.
  awallet: { paise: 0, from: '2026-12-02' },
};
const LOAN_FALLS = 12_000_00;
/** The last day each account's statements cover, where that is before today. */
const COVERED: Record<string, string> = {
  acard: `${NOW}-17`,
  acsig: `${NOW}-17`,
  acrupay: `${NOW}-17`,
  aold: '2025-09-30',
  agold: `${NOW}-17`,
  aplat: `${NOW}-17`,
  aclassic: '2025-09-30',
  awallet: '',
};
/** The cards that are owed on one bill. */
const BILLS = [
  ['agold', 'aplat'],
  ['acrupay', 'acsig'],
];
/** The accounts that share a line with this one, itself among them. */
const billOf = (id: string) => BILLS.find((b) => b.includes(id)) ?? [id];
/** As the engine has it: longer silent than this, and an account is not in net. */
const STALE = 60;
const daysApart = (a: string, b: string) => (Date.parse(b) - Date.parse(a)) / 86_400_000;
const monthEnd = (month: string) =>
  new Date(Date.UTC(Number(month.slice(0, 4)), Number(month.slice(5)), 0))
    .toISOString()
    .slice(0, 10);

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
      account: `a${account}`,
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
  for (let m = FIRST; m <= NOW; m = shift(m, 1)) {
    add(day(m, 6), 'market', 500, 'gold');
    add(day(m, 7), 'juniper', 300, 'plat');
  }
  add('2025-08-04', 'charges', 600, 'classic');
  add('2025-09-02', 'charges', 600, 'classic');
  if (options.shared)
    for (let m = FIRST; m <= NOW; m = shift(m, 1)) {
      add(day(m, 6), 'fibre', 2300, 'csig');
      add(day(m, 11), 'basket', 1700, 'crupay');
    }
  if (options.old) {
    add('2025-08-04', 'charges', 600, 'old');
    add('2025-09-02', 'charges', 600, 'old');
  }
  if (options.instalments) {
    payee('vista', 'Vista Furniture', 'shop', 'shopping');
    add('2026-08-28', 'vista', 36000, 'card', 'transfer', { plan: 'vista' });
    add('2026-08-30', null, 36000, 'card', 'transfer', {
      plan: 'vista',
      credit: true,
      name: 'Transfer to merchant EMI',
    });
    for (const number of [1, 2, 3])
      add(day(shift('2026-08', number), 10), 'vista', 12480.5, 'card', 'out', {
        plan: 'vista',
        instalment: { number, of: 3 },
      });
  }
  if (options.cardBills) {
    add('2026-11-08', null, 35255.66, 'bank', 'transfer', {
      name: 'Card bills, 3 cards',
      waiting: 7945_66,
    });
    const paidBy = `t${n}`;
    for (const [card, rupees, on] of [
      ['card', 14200, '2026-11-08'],
      ['csig', 9800, '2026-11-08'],
      ['crupay', 3310, '2026-11-09'],
    ] as const)
      add(on, null, rupees, card, 'transfer', {
        name: 'Payment received',
        paidBy,
      });
    add('2026-11-12', null, 4500, 'bank', 'transfer', {
      name: 'Card bills',
      waiting: 4500_00,
    });
  }
  if (options.phonepe) {
    payee('ferry', 'Harbour Ferry', 'shop', 'travel');
    add('2026-12-02', null, 2000, 'wallet', 'in', {
      name: 'Received',
      told: 'app_so_far',
    });
    add('2026-12-05', 'ferry', 25, 'wallet', 'out', { told: 'app_so_far' });
    add('2026-12-14', 'ferry', 300, 'card', 'out', { told: 'app_alone' });
    add('2026-12-22', 'ferry', 450, 'card', 'out', { told: 'app_so_far' });
  }
  if (options.credit)
    add('2026-12-23', null, 500000, 'card', 'transfer', {
      name: 'Payment received',
      paidBy: 'outside',
    });
  for (let i = 1; i <= (options.unplaced ?? 0); i++) {
    const id = `u${i}`;
    payee(id, `Payee ${String(i).padStart(4, '0')}`, 'shop', null);
    add('2026-12-10', id, 1000 + i, 'bank');
  }
  if (options.placed)
    for (const p of payees) if (!p.category && p.id !== 'salary') p.category = 'friends';
  for (const p of payees) {
    const guess = options.guesses?.[p.id];
    if (guess) Object.assign(p, { category: guess, guessed: true });
  }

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
    stop('st-pass', 'password', SAID.needsPassword, 'Harbour-Card-Dec.pdf'),
    stop(
      'st-acct',
      'account',
      fill(SAID.newAccountEnding, '4417'),
      'Quayside-Nov.pdf, 1 to 30 November 2026',
      {
        accounts: [
          {
            id: 'n0',
            name: 'Quayside Card',
            kind: 'card',
            ending: '4417',
            app: null,
          },
        ],
        transactions: 14,
        sample,
      },
    ),
    stop('st-figs', 'figures', SAID.notAddUp, 'Northway-Nov.pdf, 1 to 30 November 2026', {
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
    }),
  ].filter((s) => (options.stops ?? ['password', 'account', 'figures']).includes(s.row.kind));
  if (options.phonepe || options.stops?.includes('phonepe'))
    stops.push(
      stop('st-app', 'account', SAID.newAccount, 'PhonePe-Dec.pdf, 1 to 24 December 2026', {
        accounts: [
          {
            id: 'n1',
            name: 'Harbour R',
            kind: 'bank',
            ending: null,
            app: 'HARBOUR R',
          },
        ],
        transactions: 6,
        sample,
      }),
    );
  for (let n = 0; stops.length < (options.held ?? 0); n++) {
    const like = stops[n % 3]!;
    const id = `${like.row.id}-${n}`;
    stops.push({
      ...like,
      row: { ...like.row, id, detail: `Harbour-${n + 1}.pdf` },
    });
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

  if (options.phonepe)
    statements.unshift({
      id: 's-phonepe',
      file: 'PhonePe-Dec.pdf',
      about: 'PhonePe payments',
      from: '2026-12-01',
      to: '2026-12-24',
      transactions: 4,
      added: 4,
      on: '2026-12-24',
    });

  const empty = !!options.empty;
  return {
    categories: CATEGORIES(),
    payees,
    txs: empty ? [] : txs,
    accounts: empty ? [] : accountsOf(options),
    groups: {},
    stops: empty ? [] : stops,
    statements: empty ? [] : statements,
    passwords: empty
      ? []
      : [
          {
            id: 'w1',
            name: 'Harbour statements',
            opened: 'Harbour-Bank-Nov-2026.pdf',
          },
        ],
    failed: options.failed ?? [],
    reading: {
      now: options.reading?.now ?? null,
      waiting: options.reading?.waiting ?? 0,
      done: 0,
    },
    reader: options.reader ?? { state: 'ready', reason: null },
    queue: [],
    trying: [],
    mail: {
      allowed: !!options.mail?.allowed,
      trouble: options.mail?.trouble ?? null,
      checking: !!options.mail?.checking,
      run: null,
      search: options.mail?.searching
        ? {
            whole: options.mail.searching === 'whole',
            started: `${TODAY}T10:20`,
            seconds: 0,
          }
        : null,
      searched: options.mail?.searched
        ? { late: false, ...options.mail.searched, at: `${TODAY}T08:30` }
        : null,
      last: null,
      checked: options.mail?.found ? '2026-12-26T09:00' : null,
      senders: [
        ...senders(options.mail?.found ?? 'none').map((s, i) =>
          options.mail?.checking && i === 0
            ? { ...s, state: 'on' as const, fetched: 2, left: 10 }
            : s,
        ),
        ...(options.mail?.arrived ? [arrival()] : []),
      ],
    },
  };
}

export function fakeMoney(options: FakeMoneyOptions = {}) {
  let state = seed(options);
  let tokens = 0;
  let extra = 100;
  /** The parts of files on their way. */
  const uploads = new Map<string, { name: string; parts: string[] }>();

  const invalid = (message: string) => ({
    code: 'validation',
    message,
    details: null,
  });
  const missing = (message: string) => ({
    code: 'not_found',
    message,
    details: null,
  });
  const payeeOf = (t: Tx) => state.payees.find((p) => p.id === t.payee);
  /** A payee's id as it crosses the API, and back. */
  const out = (key: string) => `p${key}`;
  const keyed = (id: string) => id.slice(1);
  const categoryOf = (t: Tx): string | null =>
    t.way === 'out' || t.way === 'refund' ? (t.only ?? payeeOf(t)?.category ?? 'unsorted') : null;
  const counts = (id: string | null) => state.categories.find((c) => c.id === id)?.counts ?? true;
  const nameOfAccount = (id: string) => state.accounts.find((a) => a.id === id)!.name;
  const faceOf = (t: Tx): MoneyFace => {
    const p = payeeOf(t);
    return p
      ? { id: out(p.id), name: p.name, kind: p.kind }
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
    guessed: !t.only && !!payeeOf(t)?.guessed && (t.way === 'out' || t.way === 'refund'),
    account: nameOfAccount(t.account),
    accountId: t.account,
    balance: after(t),
    small: small(t),
    monthly: monthlyIds().includes(t.payee ?? ''),
    note: !!t.note,
    instalment: t.instalment ?? null,
    waiting: t.waiting ?? null,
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
  const openBefore = (month: string) => {
    const list: string[] = [];
    for (let m = shift(month, -1); m >= FIRST && list.length < 6; m = shift(m, -1))
      if (stateOf(m) === 'open') list.push(m);
    return list;
  };
  const column = (month: string, amount: number): MoneyColumn => ({
    month,
    amount,
    state: stateOf(month),
  });

  /** What a payment does to what its account held, or to what a card is owed. */
  const moved = (t: Tx, card: boolean) => {
    if (t.paidBy || t.credit) return -t.amount;
    const out = t.way === 'out' || t.way === 'transfer' || t.way === 'loan';
    return (out === card ? 1 : -1) * t.amount;
  };
  /** The last day the account's statements cover; empty where it has none. */
  const through = (id: string) => {
    const last = options.late && id === 'anorth' ? `${NOW}-17` : COVERED[id];
    return last ?? TODAY;
  };
  /** The newest day anything is known of it, which is what makes it long silent. */
  const newestOf = (id: string) =>
    [through(id), ...state.txs.filter((t) => t.account === id).map((t) => t.date)].sort().at(-1)!;
  /** What one account held or owed at the end of a day it is known for. */
  function closing(id: string, on: string): number | null {
    const account = state.accounts.find((a) => a.id === id);
    const opened = OPENED[id];
    if (options.untold || !account || !opened || on < opened.from) return null;
    const rows = state.txs.filter((t) => t.account === id && t.date <= on);
    if (account.kind === 'loan') {
      const months = span(monthOf(on)).filter((m) => m > FIRST).length;
      return opened.paise - months * LOAN_FALLS;
    }
    if (account.kind === 'card')
      // A bill is paid off each month, so what is owed is this month's payments.
      return rows
        .filter((t) => monthOf(t.date) === monthOf(on))
        .reduce((n, t) => n + moved(t, true), opened.paise);
    return rows.reduce((n, t) => n + moved(t, false), opened.paise);
  }
  /** Estimated past what its statements cover. */
  const balanceOf = (id: string, amount: number, on: string): MoneyDayBalance => {
    const kind = state.accounts.find((a) => a.id === id)!.kind;
    return { amount, owed: kind !== 'bank', workedOut: through(id) < on };
  };
  /** What `onDay` found, until something changes. */
  const days = new Map<string, ReturnType<typeof linesOn>>();
  /** Every account on one day, and the cards of one bill as one line. */
  function linesOn(asked: string) {
    const all = {
      bank: [] as MoneyBalance[],
      cards: [] as MoneyBalance[],
      loans: [] as MoneyBalance[],
      old: [] as MoneyBalance[],
      behind: [] as string[],
      unknown: [] as string[],
      unknownCards: [] as string[],
    };
    const reference = asked < TODAY ? asked : TODAY;
    const done = new Set<string>();
    for (const account of state.accounts) {
      if (done.has(account.id)) continue;
      const ids = billOf(account.id);
      for (const id of ids) done.add(id);
      const names = ids.map(nameOfAccount);
      // What is known since the statements is carried on, past their last day.
      const amounts = ids.map((id) => closing(id, asked));
      const stale = daysApart(newestOf(account.id), reference) > STALE;
      const covered = through(account.id);
      if (amounts.some((a) => a === null)) {
        if (account.kind !== 'loan' && !stale)
          (account.kind === 'card' ? all.unknownCards : all.unknown).push(...names);
        continue;
      }
      const amount = amounts.reduce((n: number, a) => n + a!, 0);
      const line: MoneyBalance = {
        accounts: ids.map((id) => {
          const a = state.accounts.find((x) => x.id === id)!;
          return { id, name: a.name, kind: a.kind };
        }),
        balance: balanceOf(account.id, amount, asked),
        asOf: covered && covered < asked ? covered : null,
      };
      if (stale && account.kind !== 'loan') all.old.push(line);
      else if (account.kind === 'loan') all.loans.push(line);
      else {
        (account.kind === 'card' ? all.cards : all.bank).push(line);
        if (line.balance.workedOut && account.kind === 'bank') all.behind.push(...names);
      }
    }
    all.behind.sort();
    all.unknown.sort();
    all.unknownCards.sort();
    const held = all.bank.reduce((n, b) => n + b.balance.amount, 0);
    const owed = all.cards.reduce((n, b) => n + b.balance.amount, 0);
    const net = all.bank.length ? held : null;
    const estimated = all.behind.length > 0;
    const afterCards: MoneyDayBalance | null =
      net === null || !all.cards.length
        ? null
        : {
            amount: net - owed,
            owed: false,
            workedOut: estimated || all.cards.some((c) => c.balance.workedOut),
          };
    return { ...all, held, owed, net, estimated, afterCards };
  }
  function onDay(asked: string) {
    let on = days.get(asked);
    if (!on) {
      on = linesOn(asked);
      days.set(asked, on);
    }
    return on;
  }
  /** The lines of these accounts on one day, those long silent only where all of them are. */
  function linesOf(ids: string[], on: string): MoneyBalance[] {
    const all = onDay(on);
    const mine = (l: MoneyBalance) => l.accounts.some((a) => ids.includes(a.id));
    const live = [...all.bank, ...all.cards, ...all.loans].filter(mine);
    return (live.length ? live : all.old.filter(mine)).sort((a, b) =>
      a.accounts[0]!.name.localeCompare(b.accounts[0]!.name),
    );
  }
  const total = (lines: MoneyBalance[]) =>
    lines.length ? lines.reduce((n, l) => n + l.balance.amount, 0) : null;

  const groups = () =>
    GROUPS.flatMap((g) => {
      const ids = g.accounts.filter((id) => state.accounts.some((a) => a.id === id));
      if (ids.length < 2) return [];
      const kind = state.accounts.find((a) => a.id === ids[0])!.kind;
      return [{ id: g.id, name: state.groups[g.id] ?? g.name, kind, accounts: ids }];
    });
  const groupOf = (id: string): MoneyGroupName | null =>
    groups().find((g) => g.accounts.includes(id)) ?? null;
  /** The accounts an account's or a group's id stands for; none for neither. */
  const accountsAt = (id: string): string[] =>
    groups().find((g) => g.id === id)?.accounts ??
    (state.accounts.some((a) => a.id === id) ? [id] : []);

  function member(id: string): MoneyMember {
    const a = state.accounts.find((x) => x.id === id)!;
    const list = state.txs.filter((t) => t.account === id).sort(newest);
    // Northway Bank lists no payments, and has statements all the same.
    const covered = through(id) || null;
    return {
      id,
      name: a.name,
      kind: a.kind,
      ending: a.ending || null,
      from: covered && (list.at(-1)?.date ?? OPENED[id]?.from ?? null),
      to: covered,
      gap: id === 'anorth' ? 'Nothing for March 2026' : null,
    };
  }
  /** A row of Accounts: one account, or a group. */
  function holding(id: string, on: string, courseDays: string[]): MoneyHolding {
    const ids = accountsAt(id);
    const group = groups().find((g) => g.id === id);
    const kind = state.accounts.find((a) => a.id === ids[0])!.kind;
    const lines = linesOf(ids, on);
    const reference = on < TODAY ? on : TODAY;
    const silent = (i: string) => !!group && daysApart(newestOf(i), reference) > STALE;
    const amount = total(lines);
    return {
      id,
      name: group?.name ?? nameOfAccount(id),
      kind,
      group: !!group,
      accounts: ids.filter((i) => !silent(i)).map(member),
      older: ids.filter(silent).map(member),
      lines,
      balance:
        amount === null
          ? null
          : {
              amount,
              owed: kind !== 'bank',
              workedOut: lines.some((l) => l.balance.workedOut),
            },
      asOf:
        lines
          .flatMap((l) => (l.asOf ? [l.asOf] : []))
          .sort()
          .at(0) ?? null,
      course: courseDays.map((d) => total(linesOf(ids, d))),
    };
  }

  function balances(input: { day?: string | null }): MoneyBalances {
    const asked = input.day ?? TODAY;
    const month = monthOf(asked);
    const before = monthEnd(shift(month, -1));
    const end = monthEnd(month);
    const after = asked < end ? end : monthEnd(shift(month, 1));
    const courseDays = [
      ...Array.from({ length: 12 }, (_, i) => monthEnd(shift(month, i - 12))),
      asked,
    ];
    const all = onDay(asked);
    const alone = state.accounts.filter((a) => !groupOf(a.id)).map((a) => a.id);
    const ids = [...groups().map((g) => g.id), ...alone];
    const held = ids
      .map((id) => holding(id, asked, courseDays))
      .filter((h) => h.lines.length)
      .sort((a, b) => Number(b.group) - Number(a.group) || a.name.localeCompare(b.name));
    // Those of which every account stopped long before.
    const old = (h: MoneyHolding) =>
      h.kind !== 'loan' &&
      accountsAt(h.id).every((i) => all.old.some((l) => l.accounts.some((a) => a.id === i)));
    const of = (kind: MoneyAccountKind) => held.filter((h) => h.kind === kind && !old(h));
    return {
      day: asked,
      today: TODAY,
      earlier: before >= `${FIRST}-01` ? before : null,
      later: asked < TODAY ? (after < TODAY ? after : TODAY) : null,
      net: all.net,
      estimated: all.estimated,
      afterCards: all.afterCards,
      held: all.held,
      owed: all.owed,
      behind: all.behind,
      unknown: all.unknown,
      unknownCards: all.unknownCards,
      bank: of('bank'),
      cards: of('card'),
      loans: of('loan'),
      old: held.filter(old),
      course: courseDays.map((d) => point(d, null)),
    };
  }
  const dayOn = (date: string, by: number) =>
    new Date(Date.parse(`${date}T00:00:00Z`) + by * 86_400_000).toISOString().slice(0, 10);
  const monthsIn = ({ from, to }: MoneySpan) => {
    const list: string[] = [];
    for (let m = monthOf(from); m <= monthOf(to); m = shift(m, 1)) list.push(m);
    return list;
  };
  const wholeMonths = (first: string, last: string) => ({
    from: `${first}-01`,
    to: monthEnd(last),
  });
  const within = (span: MoneySpan) =>
    state.txs.filter((t) => t.date >= span.from && t.date <= span.to);
  /** How one part of a month stands, and a span of them. */
  const stateIn = (span: MoneySpan): MoneyMonthState =>
    !within(span).length ? 'none' : span.to >= `${NOW}-01` ? 'partly' : 'open';
  const slices = (span: MoneySpan) =>
    monthsIn(span).map((m) => ({
      month: m,
      from: span.from > `${m}-01` ? span.from : `${m}-01`,
      to: span.to < monthEnd(m) ? span.to : monthEnd(m),
    }));
  /** Filed on it, or on a subcategory of it. */
  const isIn = (filed: string | null, id: string) =>
    filed === id || state.categories.find((c) => c.id === filed)?.parent === id;
  const tops = () => state.categories.filter((c) => !c.parent);
  const categorySum = (list: Tx[], id: string) => net(list.filter((t) => isIn(categoryOf(t), id)));
  function flow(span: MoneySpan, month: string | null, of: MoneyMonthState): MoneyFlow {
    const list = within(span);
    const moneyIn = sum(list.filter((t) => t.way === 'in'));
    const parts = tops()
      .filter((c) => c.counts)
      .map((c) => ({ category: c.id, amount: categorySum(list, c.id) }));
    const spent = parts.reduce((n, p) => n + p.amount, 0);
    return {
      month,
      state: of,
      moneyIn,
      spent,
      left: moneyIn - spent,
      parts: parts.filter((p) => p.amount > 0),
    };
  }
  /** What the balance can be of, the cards of one bill as one. */
  function choices() {
    const all: {
      id: string;
      name: string;
      kind: MoneyAccountKind;
      ids: string[];
    }[] = [];
    for (const a of state.accounts) {
      if (all.some((c) => c.ids.includes(a.id))) continue;
      const ids = billOf(a.id);
      all.push({
        id: a.id,
        name: ids.map(nameOfAccount).join(' and '),
        kind: a.kind,
        ids,
      });
    }
    const order = { bank: 0, card: 1, loan: 2 };
    return all.sort((a, b) => order[a.kind] - order[b.kind] || a.name.localeCompare(b.name));
  }
  function point(on: string, of: string[] | null): MoneyPoint {
    if (!of) {
      const all = onDay(on);
      return {
        day: on,
        amount: all.net,
        incomplete: all.unknown.length > 0,
        estimated: all.estimated,
        afterCards: all.afterCards,
      };
    }
    const amounts = of.map((id) => closing(id, on));
    const known = amounts.every((a) => a !== null);
    return {
      day: on,
      amount: known ? amounts.reduce((n: number, a) => n + a!, 0) : null,
      incomplete: !known,
      estimated: known && of.some((id) => through(id) < on),
      afterCards: null,
    };
  }
  /** The day before the span, then every day of 92 or fewer, else weeks and month ends. */
  function course(span: MoneySpan, of: string[] | null): MoneyPoint[] {
    if (options.untold || !state.txs.length) return [];
    const newest = of ? of.map(newestOf).sort().at(-1)! : TODAY;
    const before = dayOn(span.from, -1);
    const from = before > `${FIRST}-01` ? before : `${FIRST}-01`;
    const to = span.to < newest ? span.to : newest;
    if (from > to) return [];
    const days = new Set<string>([from, to]);
    if (daysApart(span.from, span.to) < 92)
      for (let d = from; d <= to; d = dayOn(d, 1)) days.add(d);
    else {
      if (span.from >= from && span.from <= to) days.add(span.from);
      for (let d = span.to; d >= from; d = dayOn(d, -7)) if (d <= to) days.add(d);
      for (const m of monthsIn(span))
        if (monthEnd(m) >= from && monthEnd(m) <= to) days.add(monthEnd(m));
    }
    const all = [...days].sort().map((d) => point(d, of));
    const first = all.findIndex((p) => p.amount !== null);
    return first < 0 ? [] : all.slice(first);
  }
  /** Net balance and every account on the days any of them has a point for. */
  function everyCourse(span: MoneySpan, all: ReturnType<typeof choices>) {
    const days = [
      ...new Set(
        [null, ...all.map((c) => c.ids)].flatMap((of) => course(span, of).map((p) => p.day)),
      ),
    ].sort();
    const net = days.map((d) => point(d, null));
    const accounts = all.flatMap(({ id, name, kind, ids }) => {
      const apart = (d: string) =>
        onDay(d).old.some((l) => l.accounts.some((a) => ids.includes(a.id)));
      const amounts = days.map((d) => (apart(d) ? null : point(d, ids).amount));
      if (amounts.every((a) => a === null)) return [];
      const till = through(ids[0]!);
      const asOf = till && till < days.at(-1)! ? till : null;
      const estimated = days.map((d, i) => amounts[i] !== null && point(d, ids).estimated);
      return [{ id, name, kind, asOf, amounts, estimated }];
    });
    return { net, accounts };
  }

  /** The days of a kind of period that ends today. */
  function usualSpan(kind: MoneyPeriodKind): MoneySpan {
    if (kind === 'last_month') return wholeMonths(shift(NOW, -1), shift(NOW, -1));
    const back = {
      this_month: 0,
      three: 3,
      six: 6,
      twelve: 12,
      all: 0,
      custom: 0,
    }[kind];
    return {
      from: `${kind === 'all' ? FIRST : shift(NOW, -back)}-01`,
      to: TODAY,
    };
  }
  /** A period's days, and those the arrows go to. */
  function periodOf(kind: MoneyPeriodKind, asked: MoneySpan | null) {
    if (!asked && kind === 'custom') throw invalid(SAID.firstAndLast);
    if (asked && asked.from > asked.to) throw invalid(SAID.firstAfterLast);
    if (asked && daysApart(asked.from, asked.to) > 3660) throw invalid(SAID.tenYears);
    const span = asked ?? usualSpan(kind);
    const whole =
      span.from.endsWith('-01') && (span.to === monthEnd(monthOf(span.to)) || span.to === TODAY);
    const n = monthsIn(span).length;
    const length = daysApart(span.from, span.to) + 1;
    const step = (by: number): MoneySpan =>
      whole
        ? wholeMonths(shift(monthOf(span.from), by * n), shift(monthOf(span.to), by * n))
        : {
            from: dayOn(span.from, by * length),
            to: dayOn(span.to, by * length),
          };
    const back = step(-1);
    let later: MoneySpan | null = null;
    if (kind !== 'all' && span.to < TODAY) {
      later = step(1);
      if (later.to >= TODAY)
        later =
          kind !== 'custom'
            ? usualSpan(kind)
            : {
                from: whole ? `${shift(NOW, 1 - n)}-01` : dayOn(TODAY, 1 - length),
                to: TODAY,
              };
    }
    const earlier = kind !== 'all' && back.to >= `${FIRST}-01` ? back : null;
    return { span, whole, months: n, earlier, later, back };
  }

  /** A single month's spending by each day, against a usual one. */
  function paceOf(month: string) {
    const banks = state.accounts.filter(
      (a) => a.kind === 'bank' && a.id !== 'aold' && through(a.id),
    );
    const ends = [TODAY, monthEnd(month), ...banks.map((a) => through(a.id))];
    const end = ends.sort()[0]!;
    const to = end >= `${month}-01` ? end : null;
    const counted = tops().filter((c) => c.counts);
    const by = (m: string, d: number, ids = counted.map((c) => c.id)) => {
      const list = inMonth(m).filter((t) => Number(t.date.slice(8)) <= d);
      return ids.reduce((n, id) => n + categorySum(list, id), 0);
    };
    const before = openBefore(month);
    const usualBy = (d: number, ids?: string[]) =>
      before.length < 3
        ? null
        : Math.round(before.reduce((n, m) => n + by(m, d, ids), 0) / before.length / 100) * 100;
    const days = (n: number) => Array.from({ length: n }, (_, i) => i + 1);
    const at = to ? Number(to.slice(8)) : 0;
    // What was spent runs to today; only the comparison stops where the banks do.
    const runs = Number([TODAY, monthEnd(month)].sort()[0]!.slice(8));
    const spent = days(to ? runs : 0).map((d) => by(month, d));
    const last = Number(monthEnd(month).slice(8));
    const usual = before.length < 3 ? [] : days(last).map((d) => usualBy(d)!);
    const change = usual.length && at ? spent[at - 1]! - usual[at - 1]! : null;
    const catChange = (id: string) => {
      const was = usualBy(at || last, [id]);
      return was === null ? null : by(month, at || last, [id]) - was;
    };
    // A month not yet over says so, and a sentence that stops short of its end says where.
    const soFar = TODAY <= monthEnd(month) ? SAID.soFar : '';
    const until = to && to < monthEnd(month) ? ` by the ${ordinal(at)}` : '';
    let sentence = fill(SAID.usualAfter, soFar);
    if (change !== null) {
      const top = counted
        .map((c) => ({
          name: c.name,
          by: catChange(c.id)! * Math.sign(change),
        }))
        .sort((a, b) => b.by - a.by)[0];
      const how = `${inr(Math.round(Math.abs(change) / 100) * 100)} ${change > 0 ? 'more' : 'less'} than usual`;
      sentence =
        Math.abs(change) < 10000
          ? fill(SAID.aboutSame, until)
          : `${how}${until}${top && top.by > 0 ? `, mostly ${top.name}` : ''}.`;
    }
    const pace: MoneyPace = { month, to, spent, usual, change, sentence };
    return { pace, catChange };
  }

  function paidMost(list: Tx[], most: number) {
    return state.payees
      .map((p) => {
        const mine = list.filter((t) => t.payee === p.id && categoryOf(t) && counts(categoryOf(t)));
        return {
          face: { id: out(p.id), name: p.name, kind: p.kind },
          category: p.category ?? 'unsorted',
          amount: net(mine),
          payments: mine.filter((t) => t.way === 'out').length,
        };
      })
      .filter((p) => p.amount > 0)
      .sort((a, b) => b.amount - a.amount || a.face.name.localeCompare(b.face.name))
      .slice(0, most);
  }

  function analysis(input: MoneyAnalysisInput): MoneyAnalysis {
    const kind = input.kind ?? 'this_month';
    const period = periodOf(kind, input.span ?? null);
    const { span } = period;
    const all = choices();
    let chosen: string[] | null = null;
    if (input.account) {
      chosen =
        groups().find((g) => g.id === input.account)?.accounts ??
        all.find((c) => c.ids.includes(input.account!))?.ids ??
        null;
      if (!chosen) throw invalid(SAID.noSuchAccount);
    }
    const single = period.whole && period.months === 1;
    const paced = single ? paceOf(monthOf(span.from)) : null;

    // Longer than a month: against the same shape, as many whole months before.
    const ago = (d: string) => {
      const m = shift(monthOf(d), -period.months);
      const same = `${m}-${d.slice(8)}`;
      return d === monthEnd(monthOf(d)) || same > monthEnd(m) ? monthEnd(m) : same;
    };
    // A period that ends today goes as far as the bank account furthest behind.
    const banks = state.accounts.filter(
      (a) => a.kind === 'bank' && a.id !== 'aold' && through(a.id),
    );
    const upto =
      span.to === TODAY ? [TODAY, ...banks.map((a) => through(a.id))].sort()[0]! : span.to;
    const then = period.whole
      ? { from: `${ago(span.from).slice(0, 8)}01`, to: ago(upto) }
      : period.back;
    const covered = (s: MoneySpan) =>
      s.from >= `${FIRST}-01` && slices(s).every((x) => stateIn(x) !== 'none');
    const compared = !paced && covered(span) && covered(then) ? then : null;

    const parts = slices(span);
    const months = parts.map((x) => flow(x, x.month, stateIn(x)));
    const every = (of: MoneyMonthState) => months.every((m) => m.state === of);
    const mine = within(span);
    // The months a category's line is drawn over: a single month has up to six before it.
    const trend = single
      ? slices({
          from: `${shift(monthOf(span.from), -6)}-01`,
          to: span.to,
        }).filter((x) => x.month >= FIRST)
      : parts;
    const now = compared ? within({ from: span.from, to: upto }) : [];
    const before = compared ? within(compared) : null;
    const sides = compared
      ? [flow({ from: span.from, to: upto }, null, 'open'), flow(compared, null, 'open')]
      : null;
    const compare = (counting: boolean, parent: string | null = null): MoneyCompared[] =>
      state.categories
        .filter((c) => c.counts === counting && c.parent === parent)
        .map((c) => {
          const amount = categorySum(mine, c.id);
          return {
            category: c.id,
            subcategories: parent ? [] : compare(counting, c.id),
            payees: paidMost(
              mine.filter((t) => categoryOf(t) === c.id),
              3,
            ),
            amount,
            payments: mine.filter((t) => isIn(categoryOf(t), c.id) && t.way === 'out').length,
            change: paced
              ? paced.catChange(c.id)
              : before
                ? categorySum(now, c.id) - categorySum(before, c.id)
                : null,
            months: trend.map((x) => categorySum(within(x), c.id)),
          };
        })
        .filter((c) => c.amount !== 0 || c.payments > 0)
        .sort((a, b) => b.amount - a.amount);
    return {
      kind,
      span,
      earlier: period.earlier,
      later: period.later,
      compared,
      comparedTo: compared && upto < span.to ? upto : null,
      pace: paced?.pace ?? null,
      cover:
        paced && monthOf(span.from) >= NOW
          ? `${options.late ? 'Statements' : 'Cards'} up to 17 December`
          : null,
      months,
      total: flow(span, null, every('open') ? 'open' : every('none') ? 'none' : 'partly'),
      change: sides && {
        moneyIn: sides[0]!.moneyIn - sides[1]!.moneyIn,
        spent: sides[0]!.spent - sides[1]!.spent,
        left: sides[0]!.left - sides[1]!.left,
      },
      choices: all.map(({ id, name, kind }) => ({ id, name, kind })),
      balance: course(span, chosen),
      ...everyCourse(span, all),
      categories: compare(true),
      uncounted: compare(false),
      trend: trend.map((x) => x.month),
      payees: paidMost(mine, 10),
      largest: mine
        .filter((t) => t.way === 'out' && counts(categoryOf(t)))
        .sort((a, b) => b.amount - a.amount || newest(a, b))
        .slice(0, 5)
        .map(row),
    };
  }

  function account(input: MoneyAccountInput): MoneyAccountPage {
    const ids = accountsAt(input.id);
    if (!ids.length) throw missing(SAID.noSuchAccount);
    const kind = input.kind ?? 'twelve';
    const period = periodOf(kind, input.span ?? null);
    const { span } = period;
    const head = holding(input.id, TODAY, []);
    const group = groups().find((g) => g.id === input.id);
    const bills = [...new Set(ids.map(billOf))];
    const owing = [...new Set(bills.flat())];
    const mine = within(span).filter((t) => ids.includes(t.account));
    const shown = slices(span).filter((x) => x.month >= FIRST && x.month <= NOW);

    const months = shown.slice(-13).map((x) => {
      const list = within(x).filter((t) => ids.includes(t.account));
      const own = list.filter((t) => t.way === 'transfer' || t.way === 'loan');
      const received = (t: Tx) => !!(t.paidBy || t.credit);
      const repaid = head.kind === 'loan' && x.month > FIRST ? LOAN_FALLS : 0;
      return {
        month: x.month,
        part: x.from !== `${x.month}-01` || x.to !== monthEnd(x.month) || x.month >= NOW,
        moneyIn: sum(list.filter((t) => t.way === 'in')),
        moneyOut: net(list),
        ownIn: repaid + sum(own.filter(received)),
        ownOut: sum(own.filter((t) => !received(t))),
      };
    });
    const whole = months.filter((m) => !m.part);
    const mean = (of: (m: (typeof months)[number]) => number) =>
      Math.round(whole.reduce((n, m) => n + of(m), 0) / whole.length / 100) * 100;

    const paidFor = tops()
      .map((c) => ({
        category: c.id as string | null,
        amount: categorySum(mine, c.id),
        payments: mine.filter((t) => categoryOf(t) === c.id && t.way === 'out').length,
        subcategories: [],
      }))
      .filter((c) => c.amount > 0)
      .sort((a, b) => b.amount - a.amount);
    const rest = paidFor.slice(5);
    const categories =
      paidFor.length <= 6
        ? paidFor
        : [
            ...paidFor.slice(0, 5),
            {
              category: null,
              amount: sum(rest),
              payments: rest.reduce((n, c) => n + c.payments, 0),
              subcategories: [],
            },
          ];

    // What repeats, both ways, on the account it last happened on.
    const latest = (payee: string) =>
      state.txs.filter((t) => t.payee === payee && !t.paidBy).sort(newest)[0]!;
    const thisMonth = (payee: string) => inMonth(NOW).some((t) => t.payee === payee);
    const repeats = monthlyRows(latestOpen())
      .filter((r) => ids.includes(latest(keyed(r.face.id!)).account))
      .map((r) => ({
        face: r.face,
        category: r.category,
        amount: r.amount,
        incoming: false,
        day: r.day,
        seen: thisMonth(keyed(r.face.id!)),
      }));
    const pay = latest('salary');
    if (pay && ids.includes(pay.account))
      repeats.push({
        face: faceOf(pay),
        category: null,
        amount: pay.amount,
        incoming: true,
        day: 'Around the 1st',
        seen: thisMonth('salary'),
      });
    const dayOf = (r: { day: string }) => Number(r.day.replace(/\D/g, ''));

    const lowest =
      head.kind !== 'bank'
        ? []
        : [...shown]
            .reverse()
            .flatMap((x) => {
              let low: {
                month: string;
                day: string;
                amount: number;
                estimated: boolean;
              } | null = null;
              for (let d = x.from; d <= x.to && d <= TODAY; d = dayOn(d, 1)) {
                const amounts = ids.map((i) => closing(i, d));
                if (amounts.some((a) => a === null)) continue;
                const amount = amounts.reduce((n: number, a) => n + a!, 0);
                const estimated = ids.some((i) => d > through(i));
                if (!low || amount < low.amount)
                  low = { month: x.month, day: d, amount, estimated };
              }
              return low ? [low] : [];
            })
            .slice(0, 6);

    // A bill for each whole month, paid on the 20th after, the newest one not yet.
    const cardBills =
      head.kind !== 'card'
        ? []
        : bills
            .flatMap((cards) => {
              const listed = shown.flatMap((x) => {
                const day_ = monthEnd(x.month);
                if (cards.some((i) => day_ > through(i))) return [];
                const amount = cards.reduce((n, i) => n + (closing(i, day_) ?? 0), 0);
                return amount ? [{ day: day_, month: x.month, amount }] : [];
              });
              return listed.map(({ day: on, month, amount }, i) => {
                const open = i === listed.length - 1 && month === shift(NOW, -1);
                return {
                  day: on,
                  cards: cards.map(nameOfAccount),
                  amount,
                  paid: open ? 0 : amount,
                  paidOn: open ? null : day(shift(month, 1), 20),
                };
              });
            })
            .sort((a, b) => (a.day < b.day ? 1 : a.day > b.day ? -1 : 0))
            .slice(0, 36);

    return {
      holding: head,
      sharedWith: group
        ? []
        : billOf(input.id)
            .filter((i) => i !== input.id)
            .map(nameOfAccount),
      within: group ? null : groupOf(input.id),
      today: TODAY,
      kind,
      span,
      earlier: period.earlier,
      later: period.later,
      course: course(span, owing),
      months,
      average:
        whole.length < 2
          ? null
          : {
              moneyIn: mean((m) => m.moneyIn),
              moneyOut: mean((m) => m.moneyOut),
              ownIn: mean((m) => m.ownIn),
              ownOut: mean((m) => m.ownOut),
            },
      categories,
      payees: paidMost(mine, 5),
      repeats: repeats.sort((a, b) => dayOf(a) - dayOf(b)),
      lowest,
      bills: cardBills,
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
    return state.payees
      .filter((p) => (!p.category || p.guessed) && p.id !== 'salary')
      .map((p) => {
        const list = state.txs
          .filter((t) => t.payee === p.id && t.way === 'out' && !t.only)
          .sort(newest);
        return { p, list, total: sum(list) };
      })
      .filter((x) => x.total >= (x.p.guessed ? 100000 : 1))
      .sort((a, b) => b.total - a.total || a.p.name.localeCompare(b.p.name));
  }

  function reading() {
    return { ...state.reading, failed: state.failed };
  }

  /** The categories of placed people and shops, by how many payments, most first. */
  function used(kind?: 'person' | 'shop'): string[] {
    const counts = new Map<string, number>();
    for (const t of state.txs) {
      const p = t.way === 'out' ? payeeOf(t) : undefined;
      if (!p?.category || p.kind === 'bank' || (kind && p.kind !== kind)) continue;
      const id = categoryOf(t)!;
      if (id !== 'unsorted') counts.set(id, (counts.get(id) ?? 0) + 1);
    }
    return [...counts]
      .sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]))
      .slice(0, 8)
      .map((c) => c[0]);
  }

  function overview(): MoneyOverview {
    const who = whoNames();
    return {
      reader: state.reader,
      fromMail: state.mail.allowed,
      newSenders: state.mail.allowed
        ? state.mail.senders.filter((s) => s.state === 'new' && s.withoutFile < s.mails).length
        : 0,
      empty: !state.txs.length,
      reading: reading(),
      stops: state.stops.map((s) => s.row),
      categories: state.categories,
      accounts: state.accounts.map((a) => ({
        id: a.id,
        name: a.name,
        kind: a.kind,
      })),
      groups: groups(),
      used: { all: used(), people: used('person'), shops: used('shop') },
      who: {
        count: who.length,
        guessed: who.filter((x) => x.p.guessed).length,
        total: who.reduce((n, x) => n + x.total, 0),
        faces: who.slice(0, 4).map((x) => faceOf(x.list[0]!)),
      },
      guessing: { on: false, asking: false, trouble: null, ...options.guessing },
    };
  }

  /** `1499`, `1,499`, `₹1,499`, `1499.50`: all are parts of these two, as the engine has it. */
  const amounts = (paise: number) => {
    const part = String(paise % 100).padStart(2, '0');
    const whole = Math.floor(paise / 100);
    return `${whole}.${part} ₹${whole.toLocaleString('en-IN')}.${part}`;
  };
  function hay(t: Tx): string {
    const cat = state.categories.find((c) => c.id === categoryOf(t))?.name ?? '';
    const way = t.way === 'in' ? 'money in' : t.way === 'out' ? '' : t.way;
    return [
      faceOf(t).name,
      nameOfAccount(t.account),
      cat,
      t.note,
      way,
      amounts(t.amount),
      t.printed,
    ]
      .join(' ')
      .toLowerCase();
  }
  function transactions(input: MoneyListInput): MoneyList {
    const words = (input.search ?? '').toLowerCase().split(/\s+/).filter(Boolean);
    const ids = input.account ? accountsAt(input.account) : null;
    const found = state.txs
      .filter((t) => {
        if (input.from && t.date < input.from) return false;
        if (input.to && t.date > input.to) return false;
        if (input.category && !isIn(categoryOf(t), input.category)) return false;
        if (ids && !ids.includes(t.account)) return false;
        if (!ids && t.paidBy) return false;
        if (input.payee && t.payee !== keyed(input.payee)) return false;
        if (input.direction === 'in' && t.way !== 'in') return false;
        if (input.direction === 'out' && t.way !== 'out' && t.way !== 'refund') return false;
        const text = words.length ? hay(t) : '';
        return words.every((w) => text.includes(w));
      })
      .sort(newest);
    // A day closes with a balance only where every row of the account's day is here.
    const whole = !input.category && !input.direction && !input.payee && !words.length;
    const closes = (on: string): MoneyDayBalance | null => {
      const id = input.account!;
      if (ids!.length > 1 || billOf(id).length > 1) return null;
      const amount = closing(id, on);
      return amount === null ? null : balanceOf(id, amount, on);
    };
    const size = options.page ?? 100;
    const dates = [...new Set(found.map((t) => t.date))];
    const onDate = (date: string) => found.filter((t) => t.date === date);
    // The page is `dates` from `start` up to `end`: older ones after `start`, or for `before`
    // the nearest newer ones, counted back from `end`.
    let start = 0;
    let end = 0;
    let taken = 0;
    if (input.before) {
      end = dates.filter((d) => d > input.before!).length;
      for (start = end; start > 0 && taken < size; start--)
        taken += onDate(dates[start - 1]!).length;
    } else {
      start = input.after ? dates.filter((d) => d >= input.after!).length : 0;
      for (end = start; end < dates.length && taken < size; end++)
        taken += onDate(dates[end]!).length;
    }
    const days = dates.slice(start, end).map((date) => {
      const list = onDate(date);
      return {
        date,
        out: net(list),
        moneyIn: sum(list.filter((t) => t.way === 'in')),
        balance: whole && input.account ? closes(date) : null,
        net: whole && !input.account ? netOn(date) : null,
        rows: list.map(row),
      };
    });
    return {
      count: found.length,
      out: net(found),
      moneyIn: sum(found.filter((t) => t.way === 'in')),
      days,
      next: end < dates.length ? (days.at(-1)?.date ?? null) : null,
      prev: start > 0 ? (days[0]?.date ?? null) : null,
      months: [...new Set(dates.map(monthOf))].map((month) => {
        const list = found.filter((t) => monthOf(t.date) === month);
        return {
          month,
          count: list.length,
          spent: tops()
            .filter((c) => c.counts)
            .reduce((n, c) => n + categorySum(list, c.id), 0),
          moneyIn: sum(list.filter((t) => t.way === 'in')),
        };
      }),
    };
  }

  /** Net balance at the end of a day, none where it is not known. */
  function netOn(on: string): MoneyPoint | null {
    const at = point(on, null);
    return at.amount === null ? null : at;
  }

  /** `incoming`: the money in of one transaction is being looked at. */
  function payee(id: string, incoming?: boolean): MoneyPayee {
    const p = state.payees.find((x) => x.id === keyed(id));
    if (!p) throw missing(SAID.noPayee);
    const list = state.txs.filter((t) => t.payee === p.id).sort(newest);
    const payments = list.filter((t) => t.way === 'out').length;
    const came = incoming ?? payments === 0;
    const monthly = monthlyRows(latestOpen()).find((r) => r.face.id === out(p.id));
    const first = list.filter((t) => t.way === 'out').at(-1);
    return {
      face: { id: out(p.id), name: p.name, kind: p.kind },
      was:
        p.name.toUpperCase() === p.printed || p.printed.startsWith(p.name.toUpperCase())
          ? null
          : p.printed,
      category: p.category ?? 'unsorted',
      placed: !!p.category,
      guessed: !!p.guessed,
      paid: sum(list.filter((t) => t.way === 'out')),
      received: sum(list.filter((t) => t.way === 'in' || t.way === 'refund')),
      payments,
      entries: list.length,
      monthly:
        monthly && first
          ? `${inr(monthly.amount)} every month, around the ${monthly.day.slice(11)}, since ${NAMES[Number(first.date.slice(5, 7)) - 1]}`
          : null,
      columns: span(NOW).map((m) => {
        const month = list.filter((t) => monthOf(t.date) === m);
        return column(m, came ? sum(month.filter((t) => t.way !== 'out')) : net(month));
      }),
      latest: list.slice(0, 30).map(row),
    };
  }

  const find = (id: string) => {
    const t = state.txs.find((x) => x.id === id);
    if (!t) throw missing(SAID.noTransaction);
    return t;
  };
  /** What the account held or owed right after a payment; on a card, its whole bill. */
  function after(t: Tx): MoneyDayBalance | null {
    const ids = billOf(t.account).filter((id) => state.accounts.some((a) => a.id === id));
    const closes = ids.map((id) => closing(id, t.date));
    if (closes.some((c) => c === null)) return null;
    const card = state.accounts.find((a) => a.id === t.account)!.kind === 'card';
    const later = state.txs.filter(
      (o) => ids.includes(o.account) && o.date === t.date && newest(o, t) < 0,
    );
    const amount =
      closes.reduce((n: number, c) => n + c!, 0) - later.reduce((n, o) => n + moved(o, card), 0);
    return balanceOf(t.account, amount, t.date);
  }
  /** What the account on the other side of a transfer held or owed at the end of its day. */
  function otherSide(t: Tx): MoneyDayBalance | null {
    const paysCards = t.waiting !== undefined || state.txs.some((o) => o.paidBy === t.id);
    if (t.way !== 'transfer' || t.plan || paysCards) return null;
    const id = t.paidBy ? 'abank' : 'acard';
    const amount = closing(id, t.date);
    return amount === null ? null : balanceOf(id, amount, t.date);
  }
  function planOf(t: Tx): MoneyTransaction['plan'] {
    if (!t.plan) return null;
    const all = state.txs.filter((o) => o.plan === t.plan).sort((a, b) => newest(b, a));
    const purchase = all.find((o) => !o.instalment && !o.credit);
    return {
      purchase: purchase ? row(purchase) : null,
      instalments: all.filter((o) => o.instalment).map(row),
    };
  }
  function transaction(id: string): MoneyTransaction {
    const t = find(id);
    const a = state.accounts.find((x) => x.id === t.account)!;
    return {
      row: row(t),
      account: `${a.name}, ending ${a.ending}`,
      accountName: a.name,
      time: t.time,
      note: t.note,
      after: after(t),
      afterWith: billOf(t.account)
        .filter((i) => i !== t.account)
        .map(nameOfAccount),
      told: t.told ?? 'statement',
      net: netOn(t.date),
      transferAfter: otherSide(t),
      printed: [
        {
          from: t.told
            ? 'PhonePe-Dec.pdf'
            : (state.statements.find((s) => s.id === t.statement)?.file ?? 'Harbour-Bank.pdf'),
          text: t.printed,
        },
      ],
      transfer:
        t.way !== 'transfer' || t.plan || t.waiting
          ? null
          : t.paidBy
            ? 'From Harbour Bank'
            : 'To Harbour Card',
      plan: planOf(t),
      cardsPaid: state.txs
        .filter((o) => o.paidBy === t.id)
        .sort((a, b) => newest(b, a))
        .map((o) => ({
          id: o.id,
          card: nameOfAccount(o.account),
          date: o.date,
          amount: o.amount,
        })),
      canUnlink: t.way === 'transfer',
      onlyThis: !!t.only,
      payee: t.payee && t.way !== 'loan' ? payee(out(t.payee), t.way === 'in') : null,
    };
  }

  function monthly(): MoneyMonthly {
    const month = latestOpen();
    const rows = monthlyRows(month);
    const group = (r: (typeof rows)[number]) =>
      ['loans', 'investments'].includes(r.category ?? '')
        ? 0
        : r.category === 'home'
          ? 1
          : r.face.kind === 'person'
            ? 2
            : 3;
    const names = ['Loans and investments', 'Home and bills', 'People', 'Other'];
    return {
      month,
      total: sum(rows),
      seen: rows.filter((r) => inMonth(month).some((t) => out(t.payee ?? '') === r.face.id)).length,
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
      face: { id: out(p.id), name: p.name, kind: p.kind },
      guess: p.guessed ? p.category : null,
      suggested: p.category ? null : (options.suggestions?.[p.id] ?? null),
      total,
      payments: list.length,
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
      statements: state.statements,
      passwords: state.passwords,
      categories: state.categories
        .filter((c) => c.id !== 'unsorted')
        .map((c) => ({
          category: c,
          payees: state.payees.filter((p) => isIn(p.category, c.id)).length,
          transactions: state.txs.filter((t) => isIn(categoryOf(t), c.id)).length,
        })),
    };
  }

  type Done = { message: string; token: string; undo?: boolean };
  let listen: (written: Written) => void = () => {};
  let changed = () => {};
  /** What the engine does of itself a moment after a change. */
  const later: (() => void)[] = [];
  const settle = () => {
    if (!later.length) return;
    for (const run of later.splice(0)) run();
    changed();
  };
  const soon = (run: () => void) => {
    later.push(run);
    if (!options.slow) setTimeout(settle, 30);
  };
  let amend: (token: string, title: string) => void = () => {};
  /** What can be taken back, the newest last. */
  const undos: { token: string; before: State; detail: string }[] = [];
  const keep = (detail: string) => {
    const token = `money:${++tokens}`;
    undos.push({ token, before: structuredClone(state), detail });
    return token;
  };
  /** One change: said, written in Activity, and taken back whole by Undo. */
  function change(
    run: () => {
      message: string;
      title: string;
      detail: string;
      item?: string;
    },
  ): Done {
    const token = keep('');
    let made: ReturnType<typeof run>;
    try {
      made = run();
    } catch (error) {
      undos.pop();
      throw error;
    }
    const { message, title, detail, item = null } = made;
    undos.at(-1)!.detail = detail;
    listen({ title, detail, item, token });
    return { message, token, undo: true };
  }
  /** `1 to 24 December 2026`, as a statement's period is said. */
  const period = (from: string, to: string) =>
    `${Number(from.slice(8))} to ${Number(to.slice(8))} ${NAMES[Number(to.slice(5, 7)) - 1]} ${to.slice(0, 4)}`;
  /** A file that has opened is counted by itself, which Undo takes out again. */
  function count(id: string, file: string, about: string) {
    const to = day(NOW, 24);
    const detail = `${about}, ${period(day(NOW, 1), to)}`;
    const token = keep(detail);
    state.statements.unshift({
      id,
      file,
      about,
      from: day(NOW, 1),
      to,
      transactions: 3,
      added: 3,
      on: TODAY,
    });
    listen({ title: SAID.statementCounted, detail, item: null, token });
  }
  const quiet = (): Done => ({ message: '', token: '' });
  const taken = (id: string, name: string) =>
    state.categories.some((c) => c.id !== id && c.name.toLowerCase() === name.toLowerCase());

  const held = (id: string) => {
    const stop = state.stops.find((s) => s.row.id === id);
    if (!stop) throw missing(SAID.noStatement);
    return stop;
  };
  /** A held statement is counted or dropped. */
  function solve(id: string, message: string, title: string) {
    return change(() => {
      const stop = held(id);
      state.stops = state.stops.filter((s) => s !== stop);
      return { message, title, detail: stop.row.detail };
    });
  }
  /** What each added file holds, to know the very same one again. */
  const contents = new Map<string, string>();

  function addFile(input: {
    upload: string;
    name: string;
    part: number;
    parts: number;
    data: string;
  }): Done {
    if (input.data.length > 700_000) throw invalid('That part is too large.');
    const sent = uploads.get(input.upload) ?? { name: input.name, parts: [] };
    sent.parts[input.part] = input.data;
    uploads.set(input.upload, sent);
    if (sent.parts.filter((p) => p !== undefined).length < input.parts) return quiet();
    uploads.delete(input.upload);
    const holds = sent.parts.join('');
    if (contents.has(holds)) {
      const on = contents.get(holds)!;
      const date = `${Number(on.slice(8))} ${NAMES[Number(on.slice(5, 7)) - 1]}`;
      throw invalid(fill(SAID.alreadyAdded, date));
    }
    contents.set(holds, TODAY);
    if (state.reading.now) {
      state.queue.push(input.name);
      state.reading.waiting++;
    } else state.reading.now = input.name;
    return quiet();
  }

  /** A look for senders, whose answer comes a moment later. */
  function findSenders() {
    state.mail.search = { whole: true, started: `${TODAY}T10:20`, seconds: 0 };
    soon(() => {
      state.mail.search = null;
      const known = new Set(state.mail.senders.map((s) => s.address));
      const added = senders('some').filter((s) => !known.has(s.address));
      state.mail.senders.push(...added);
      const found = added.filter((s) => s.withoutFile < s.mails).length;
      state.mail.searched = { at: `${TODAY}T10:20`, found, late: false };
    });
  }
  function fetch() {
    state.mail.checking = true;
    soon(() => {
      state.mail.checking = false;
      state.mail.checked = `${TODAY}T10:20`;
      for (const s of state.mail.senders) {
        if (!s.left) continue;
        const what = s.left === 1 ? 'statement' : 'statements';
        const detail = `${s.name || s.address}, ${s.left} ${what}`;
        listen({ title: SAID.fromMail, detail, item: null, token: null });
        s.fetched += s.left;
        s.left = 0;
      }
    });
  }
  /**
   * Those found by themselves first, then on, then those to decide about, then those off; the
   * most mails first.
   */
  const ordered = () => {
    const rank = (s: MoneySender) =>
      s.state === 'new' ? (s.arrived ? 0 : 2) : s.state === 'on' ? 1 : 3;
    return state.mail.senders
      .map((s) => ({ ...s, arrived: s.arrived && s.state === 'new' }))
      .sort((a, b) => rank(a) - rank(b) || b.mails - a.mails);
  };

  return {
    settle,
    get allowed() {
      return state.mail.allowed;
    },
    /** The user turns "Get statements from Mail" on or off: on, it looks for senders. */
    setMail(allowed: boolean) {
      state.mail.allowed = allowed;
      if (!allowed) {
        state.mail.checking = false;
        state.mail.search = null;
        return;
      }
      // Turned on, it searches every time, and then looks at the senders already on.
      findSenders();
      if (state.mail.senders.some((s) => s.state === 'on')) later.push(fetch);
    },
    /** Another sender has been found. */
    found(address: string) {
      const name = address.split('@')[0]!;
      state.mail.senders.push(sender(address, name, 3, 'Statement', { arrived: true }));
      changed();
    },
    /** Told when something has changed by itself. */
    onChange(run: () => void) {
      changed = run;
    },
    /** Another statement is held back from now on. */
    waits(id: string, kind: 'password' | 'account' | 'figures') {
      const like = seed({}).stops.find((s) => s.row.kind === kind)!;
      const row = { ...like.row, id, detail: `${id}.pdf` };
      state.stops.push({
        ...like,
        row,
        accounts: like.accounts.map((a) => ({ ...a, id: 'n9', name: id })),
      });
      changed();
    },
    /** Told of every line written in Activity. */
    onRecord(run: (written: Written) => void) {
      listen = run;
    },
    /** Told of a line that is to say something else, with nothing left to undo. */
    onAmend(run: (token: string, title: string) => void) {
      amend = run;
    },
    undo(token: string) {
      const at = undos.findIndex((u) => u.token === token);
      if (at < 0) throw missing(SAID.noUndo);
      // The engine refuses where the same thing changed again; here, only the newest goes back.
      if (at !== undos.length - 1) throw invalid(SAID.later);
      state = undos.pop()!.before;
      // A sender that is on again is looked at.
      if (state.mail.senders.some((s) => s.state === 'on' && s.left)) fetch();
      return { message: SAID.undone, undo: null };
    },
    /** The file being read is done, and the next starts. A `name` with "not" fails. */
    finishReading() {
      // A locked file being tried answers first.
      const tried = state.trying.shift();
      if (tried) {
        const { stop, at, password, keep: kept, token } = tried;
        state.reading.waiting = Math.max(0, state.reading.waiting - 1);
        if (password !== 'open sesame') {
          state.stops.splice(at, 0, { ...stop, wrong: true });
          undos.splice(
            undos.findIndex((u) => u.token === token),
            1,
          );
          amend(token, SAID.didNotOpen);
        } else {
          const file = stop.row.detail.split(',')[0]!;
          if (kept)
            state.passwords.push({
              id: `w${++extra}`,
              name: `For ${file}`,
              opened: file,
            });
          count(stop.row.id, file, 'Harbour Card');
        }
        return;
      }
      const name = state.reading.now;
      if (!name) return;
      if (/not/i.test(name)) {
        const reason = 'This is not a statement.';
        state.failed.push({ id: `s${++extra}`, file: name, reason });
        const detail = `${name}: ${reason}`;
        listen({
          title: SAID.notRead,
          detail,
          item: null,
          token: null,
          failed: true,
        });
      } else {
        state.reading.done++;
        count(`s${++extra}`, name, 'Harbour Bank');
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
      days.clear();
      const p = (input ?? {}) as Record<string, string>;
      const answers: Record<string, () => unknown> = {
        overview,
        account: () => account(input as MoneyAccountInput),
        transactions: () => transactions(p as MoneyListInput),
        transaction: () => transaction(p.id!),
        payee: () => payee(p.id!),
        monthly,
        balances: () => balances(p),
        analysis: () => analysis(input as MoneyAnalysisInput),
        who,
        stop: () => {
          const tried = state.trying.find((t) => t.stop.row.id === p.id);
          if (tried) return { ...tried.stop, wrong: false, trying: true };
          const stop = state.stops.find((s) => s.row.id === p.id);
          if (!stop) throw missing(SAID.noStop);
          return stop;
        },
        holdings,
        mail: () => ({ ...state.mail, senders: ordered() }),
      };
      if (!answers[name])
        throw {
          code: 'not_found',
          message: `No query ${name}.`,
          details: null,
        };
      return structuredClone(answers[name]());
    },
    act(name: string, input: unknown): Done {
      days.clear();
      // biome-ignore lint/suspicious/noExplicitAny: each action reads its own shape.
      const p = input as any;
      const account = (id: string) => {
        const found = state.accounts.find((a) => a.id === id);
        if (!found) throw missing(SAID.noAccount);
        return found;
      };
      const chosen = (id: string) => {
        const found = state.categories.find((c) => c.id === id && id !== 'unsorted');
        if (!found) throw invalid(SAID.choose);
        return found.name;
      };
      const person = (id: string) => {
        const found = state.payees.find((x) => x.id === keyed(id));
        if (!found) throw missing(SAID.noPayee);
        return found;
      };
      switch (name) {
        case 'add_file':
          return addFile(p);
        case 'set_up_again':
          if (state.reader.state !== 'failed') throw invalid(SAID.noSetUp);
          state.reader = { state: 'setting_up', reason: null };
          listen({
            title: SAID.setUpAgain,
            detail: '',
            item: null,
            token: null,
          });
          return { message: SAID.settingUp, token: '' };
        case 'password': {
          if (!p.password) throw invalid(SAID.typePassword);
          // As the engine does it: taken at once, and tried by the reader a moment later.
          const done = change(() => {
            const stop = held(p.id);
            const at = state.stops.indexOf(stop);
            state.stops.splice(at, 1);
            state.trying.push({
              stop,
              at,
              password: p.password,
              keep: p.keep,
              token: '',
            });
            state.reading.waiting++;
            const file = stop.row.detail.split(',')[0]!;
            return {
              message: SAID.reading,
              title: SAID.passwordEntered,
              detail: fill(SAID.forFile, file),
            };
          });
          state.trying.at(-1)!.token = done.token;
          return done;
        }
        case 'accept_account':
          return change(() => {
            const stop = held(p.id);
            const names: string[] = [];
            for (const wanted of stop.accounts) {
              const a = (p.accounts as MoneyAcceptAccount[]).find((x) => x.id === wanted.id);
              if (!a) throw invalid(SAID.whichIs);
              if (a.same) {
                const same = account(a.same);
                if (same.kind !== a.kind) throw invalid(SAID.otherKind);
                names.push(same.name);
                continue;
              }
              if (!a.name.trim()) throw invalid(SAID.nameAccount);
              if (state.accounts.some((x) => x.name.toLowerCase() === a.name.toLowerCase()))
                throw invalid(SAID.accountName);
              state.accounts.push({
                id: `a${++extra}`,
                name: a.name,
                kind: a.kind,
                ending: '4417',
              });
              names.push(a.name);
            }
            state.stops = state.stops.filter((s) => s !== stop);
            // Others that waited for the same account are counted a moment later.
            const same = (s: MoneyStop) => s.accounts.some((a) => a.id === stop.accounts[0]!.id);
            soon(() => {
              state.stops = state.stops.filter((s) => !same(s));
            });
            return {
              message: `${SAID.accountAdded}.`,
              title: SAID.accountAdded,
              detail: names.join(', '),
            };
          });
        case 'count_anyway':
          return solve(p.id, SAID.counted, SAID.countedAnyway);
        case 'leave_out': {
          const failed = state.failed.find((f) => f.id === p.id);
          if (failed)
            return change(() => {
              state.failed = state.failed.filter((f) => f !== failed);
              return {
                message: SAID.dismissed,
                title: SAID.fileDismissed,
                detail: failed.file,
              };
            });
          return solve(p.id, SAID.leftOut, SAID.statementLeftOut);
        }
        case 'categorise':
          return change(() => {
            const to = chosen(p.category);
            const list = (p.ids as string[]).map(find);
            for (const t of list) {
              if (t.way !== 'out' && t.way !== 'refund')
                throw invalid('Money in and transfers have no category.');
              const who = payeeOf(t);
              if (p.payee && who) {
                who.category = p.category;
                who.guessed = false;
                for (const other of state.txs) if (other.payee === who.id) other.only = null;
              } else t.only = p.category;
            }
            const payees = new Set(list.map((t) => t.payee));
            const who =
              payees.size === 1 ? faceOf(list[0]!).name : fill(SAID.payments, String(list.length));
            return {
              message: fill(SAID.filed, to),
              title: SAID.categoryChanged,
              detail: `${who}, ${to}`,
              item: list.length === 1 ? list[0]!.id : undefined,
            };
          });
        case 'place':
          return change(() => {
            const to = chosen(p.category);
            const who = person(p.id);
            who.category = p.category;
            who.guessed = false;
            return {
              message: fill(SAID.placed, who.name, to),
              title: SAID.sorted,
              detail: `${who.name}, ${to}`,
              item: `payee:${p.id}`,
            };
          });
        case 'rename_payee':
          return change(() => {
            const who = person(p.id);
            const own = who.printed.toLowerCase().replace(/\b\w/g, (c) => c.toUpperCase());
            who.name = p.name.trim() || own;
            return {
              message: SAID.renamed,
              title: SAID.payeeRenamed,
              detail: who.name,
              item: `payee:${p.id}`,
            };
          });
        case 'note':
          return change(() => {
            const t = find(p.id);
            t.note = p.text.trim();
            const title = t.note ? SAID.noteSaved : SAID.noteRemoved;
            return {
              message: `${title}.`,
              title,
              detail: faceOf(t).name,
              item: t.id,
            };
          });
        case 'not_transfer':
          return change(() => {
            const t = find(p.id);
            const detail = faceOf(t).name;
            t.way = 'out';
            return {
              message: SAID.countsNow,
              title: SAID.notTransfer,
              detail,
              item: t.id,
            };
          });
        case 'category_save':
          if (!p.name.trim()) throw invalid(SAID.nameCategory);
          if (p.id === 'unsorted') throw invalid(SAID.cannotChange);
          if (taken(p.id, p.name)) throw invalid(SAID.categoryName);
          return change(() => {
            const next = {
              ...category(p.id, p.name, p.colour, p.icon, p.counts),
              parent: p.parent ?? null,
            };
            const was = state.categories.find((c) => c.id === p.id);
            if (p.new) state.categories.splice(-1, 0, next);
            else state.categories = state.categories.map((c) => (c.id === p.id ? next : c));
            for (const sub of state.categories)
              if (sub.parent === p.id && was && sub.colour === was.colour) sub.colour = p.colour;
            const title = p.new ? SAID.categoryAdded : SAID.categoryChanged;
            return { message: `${title}.`, title, detail: p.name };
          });
        case 'category_remove':
          return change(() => {
            const gone = chosen(p.id);
            if (isIn(p.to, p.id) || !state.categories.some((c) => c.id === p.to))
              throw invalid(SAID.whereTo);
            const all = state.categories.filter((c) => c.id === p.id || c.parent === p.id);
            const ids = new Set(all.map((c) => c.id));
            state.categories = state.categories.filter((c) => !ids.has(c.id));
            const to = p.to === 'unsorted' ? null : p.to;
            for (const who of state.payees) if (ids.has(who.category ?? '')) who.category = to;
            for (const t of state.txs) if (ids.has(t.only ?? '')) t.only = p.to;
            return {
              message: `${SAID.categoryRemoved}.`,
              title: SAID.categoryRemoved,
              detail: gone,
            };
          });
        case 'rename_account':
          return change(() => {
            const found = account(p.id);
            if (!p.name.trim()) throw invalid(SAID.nameAccount);
            if (
              state.accounts.some(
                (a) => a !== found && a.name.toLowerCase() === p.name.toLowerCase(),
              )
            )
              throw invalid(SAID.accountName);
            if (groups().some((g) => g.name.toLowerCase() === p.name.toLowerCase()))
              throw invalid(SAID.accountName);
            found.name = p.name.slice(0, 40);
            return {
              message: SAID.renamed,
              title: SAID.accountRenamed,
              detail: p.name,
            };
          });
        case 'rename_group':
          return change(() => {
            const found = groups().find((g) => g.id === p.id);
            if (!found) throw missing(SAID.noGroup);
            if (p.name.trim()) state.groups[p.id] = p.name.trim().slice(0, 40);
            else delete state.groups[p.id];
            const detail = groups().find((g) => g.id === p.id)!.name;
            const same = (a: { name: string }) => a.name.toLowerCase() === detail.toLowerCase();
            if (state.accounts.some(same) || groups().some((g) => g.id !== p.id && same(g))) {
              delete state.groups[p.id];
              throw invalid(SAID.accountName);
            }
            return { message: SAID.renamed, title: SAID.groupRenamed, detail };
          });
        case 'password_save':
          if (!p.name.trim() || !p.password) throw invalid(SAID.nameAndPassword);
          return change(() => {
            state.passwords.push({
              id: `w${++extra}`,
              name: p.name,
              opened: null,
            });
            return {
              message: `${SAID.passwordSaved}.`,
              title: SAID.passwordSaved,
              detail: p.name,
            };
          });
        case 'password_remove':
          return change(() => {
            const found = state.passwords.find((x) => x.id === p.id);
            if (!found) throw missing(SAID.noPassword);
            state.passwords = state.passwords.filter((x) => x !== found);
            return {
              message: `${SAID.passwordRemoved}.`,
              title: SAID.passwordRemoved,
              detail: found.name,
            };
          });
        case 'statement_remove':
          return change(() => {
            const found = state.statements.find((x) => x.id === p.id);
            if (!found) throw missing(SAID.noStatement);
            state.statements = state.statements.filter((x) => x !== found);
            state.txs = state.txs.filter((t) => t.statement !== p.id);
            const detail =
              found.from && found.to
                ? `${found.about}, ${period(found.from, found.to)}`
                : found.about;
            return {
              message: `${SAID.statementRemoved}.`,
              title: SAID.statementRemoved,
              detail,
            };
          });
        case 'mail_find':
        case 'mail_check':
          if (!state.mail.allowed) throw invalid(SAID.mailFirst);
          if (name === 'mail_find') findSenders();
          else fetch();
          // The page shows what is under way, so nothing is said.
          return quiet();
        case 'mail_sender': {
          if (!state.mail.allowed) throw invalid(SAID.mailFirst);
          const found = state.mail.senders.find((s) => s.address === p.address);
          if (!found) throw missing(SAID.noSender);
          const to = p.on ? 'on' : 'off';
          if (found.state === to && found.back === p.back)
            throw invalid(p.on ? SAID.sameTime : SAID.alreadyOff);
          const title =
            found.state === to ? SAID.senderTime : p.on ? SAID.senderOn : SAID.senderOff;
          return change(() => {
            // Found again: what `change` kept is a copy of how things were.
            const s = state.mail.senders.find((s) => s.address === p.address)!;
            s.state = to;
            s.back = p.back;
            const months: Record<string, number> = {
              new: 0,
              three: 3,
              six: 6,
              twelve: 12,
            };
            const wanted = p.on ? Math.min(s.mails - s.withoutFile, months[p.back] ?? 999) : 0;
            s.left = Math.max(0, wanted - s.fetched);
            if (s.left) fetch();
            return { message: `${title}.`, title, detail: s.name || s.address };
          });
        }
        default:
          throw missing(`Transactions cannot ${name}.`);
      }
    },
    figure() {
      // Nothing on Home while nothing has been counted.
      if (!state.txs.length) return null;
      days.clear();
      const view = analysis({});
      const rupees = (paise: number) => inr(Math.round(paise / 100) * 100);
      const parts = view.categories.filter((c) => c.amount > 0);
      const segment = (label: string, amount: number, colour: string) => ({
        label,
        value: amount / 100,
        display: rupees(amount),
        colour,
      });
      const segments = parts.slice(0, 3).map((s) => {
        const c = state.categories.find((c) => c.id === s.category)!;
        return segment(c.name, s.amount, c.colour);
      });
      const rest = sum(parts.slice(3));
      if (rest > 0) segments.push(segment(SAID.everythingElse, rest, 'grey'));
      const d = view.pace!.change;
      const detail =
        d === null
          ? SAID.figureAfter
          : Math.abs(d) < 10000
            ? SAID.figureSame
            : `${rupees(Math.abs(d))} ${d > 0 ? 'more' : 'less'} than usual`;
      return {
        value: rupees(view.total.spent),
        unit: `spent in ${NAMES[Number(NOW.slice(5)) - 1]} so far`,
        detail,
        bar: segments.length
          ? { segments, total: segments.reduce((n, s) => n + s.value, 0) }
          : null,
        link: null,
      };
    },
    waiting() {
      const actions = {
        password: 'Enter password',
        account: 'Look',
        figures: 'See figures',
      };
      return state.stops.map((s) => ({
        item: { module: 'money', id: `stop:${s.row.id}` },
        title: s.row.title,
        subtitle: s.row.detail,
        since: 'today',
        action: actions[s.row.kind],
        quickAct: null,
      }));
    },
  };
}
export type FakeMoney = ReturnType<typeof fakeMoney>;
