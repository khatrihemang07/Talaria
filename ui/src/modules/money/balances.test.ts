/** The four places, what was held and owed on a day, and lists of days, as the user presses them. */
import { fireEvent, screen, waitFor, within } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { FakeOptions } from '../../test/fake-engine';
import { dialog, places, renderApp } from '../../test/render';
import { dayLong, rupees } from './format';
import type { MoneyBalances, MoneyList, MoneyTransaction } from './types';

type App = Awaited<ReturnType<typeof renderApp>>;

const android = { platform: 'android' as const };
const companion = {
  platform: 'android' as const,
  name: 'Phone',
  role: 'companion' as const,
  engineName: 'Sam’s Mac',
};

async function open(options: FakeOptions = {}, width = 1440): Promise<App> {
  const app = await renderApp({ modules: ['money'], money: {}, ...options }, width);
  await app.user.click(within(places()).getByRole('button', { name: /^Transactions/ }));
  await waitFor(() => expect(tabs()).toBeTruthy());
  return app;
}
const tabs = () => screen.getByRole('radiogroup', { name: 'Transactions' });
const tab = (name: string) => within(tabs()).getByRole('radio', { name });
const place = (app: App, name: string) => app.user.click(tab(name));
const region = (name: string | RegExp) => screen.getByRole('region', { name });
const text = (el: Element) => el.textContent?.replace(/\s+/g, ' ') ?? '';
const back = async () => {
  window.talaria?.handleBack();
  await new Promise((r) => setTimeout(r, 0));
};
const says = (app: App, day?: string) =>
  app.engine.money.query('balances', day ? { day } : {}) as MoneyBalances;
const field = () => screen.getByLabelText('Day') as HTMLInputElement;
const net = () => region(/^Net balance on /);
const shows = (day: string) => waitFor(() => expect(field().value).toBe(day));
const choose = async (day: string) => {
  await fireEvent.change(field(), { target: { value: day } });
  await shows(day);
};
async function balances(options: FakeOptions = {}, width = 1440) {
  const app = await open(options, width);
  await place(app, 'Balances');
  await waitFor(() => expect(net()).toBeTruthy());
  return app;
}
const line = (group: string, name: RegExp) => within(region(group)).getByRole('button', { name });
const listed = () => region('Transactions');
const shownList = () => waitFor(() => expect(listed().querySelector('[data-key]')).toBeTruthy());

afterEach(() => vi.restoreAllMocks());

describe('the four places', () => {
  it('are Overview, Transactions, Balances and Analysis', async () => {
    await open();
    expect(within(tabs()).getAllByRole('radio').map(text)).toEqual(
      ['Overview', 'Transactions', 'Balances', 'Analysis'].map((n) => expect.stringContaining(n)),
    );
  });

  it('keeps Every month as the last part of Analysis', async () => {
    const app = await open();
    await place(app, 'Analysis');
    await waitFor(() => expect(region('What repeats')).toBeTruthy());
    expect(screen.getByRole('heading', { name: 'Every month' })).toBeTruthy();
  });

  it('opens Every month from Overview, scrolled to it, and Back returns', async () => {
    const scrolled = vi.fn();
    Element.prototype.scrollIntoView = scrolled;
    const app = await open({ device: android }, 390);
    await app.user.click(within(region('Every month')).getByRole('button', { name: /^All \d/ }));
    const heading = () => screen.getByRole('heading', { name: 'Every month' });
    await waitFor(() => expect(document.activeElement).toBe(heading()));
    expect(scrolled).toHaveBeenCalled();
    expect(tab('Analysis').getAttribute('aria-checked')).toBe('true');
    await back();
    await waitFor(() => expect(region('Where it went')).toBeTruthy());
    // @ts-expect-error jsdom has none of its own.
    delete Element.prototype.scrollIntoView;
  });
});

describe('Balances', () => {
  it('opens on the last day of the month on Overview, with net and its sentence', async () => {
    const app = await balances();
    await shows('2026-11-30');
    const said = says(app, '2026-11-30');
    expect(text(net())).toContain('Net balance on 30 November');
    expect(text(net())).toContain(rupees(said.net!));
    expect(text(net())).toContain('Held in your bank accounts. Cards and loans are not in it.');
    expect(text(region('Bank accounts'))).toContain('Harbour Bank');
    expect(text(region('Bank accounts'))).toContain('·· 4021');
    expect(text(region('Cards, not in net'))).toContain(`${rupees(said.owed)} owed`);
    // A loan is listed and not counted.
    expect(line('Loans, not in net', /^Northway Loan, .* owed\. Show payments/)).toBeTruthy();
    expect(said.owed).toBeGreaterThan(0);
    expect(said.net).toBe(said.held);
  });

  it('follows the month chosen on Overview', async () => {
    const app = await open();
    const chart = screen.getByRole('group', { name: 'Spent in each month, by category' });
    await app.user.click(within(chart).getByRole('button', { name: /^October 2026, spent/ }));
    await waitFor(() => expect(region('Spent in October')).toBeTruthy());
    await place(app, 'Balances');
    await waitFor(() => expect(net()).toBeTruthy());
    await shows('2026-10-31');
  });

  it('steps between month ends and to today, keeping the keyboard', async () => {
    const app = await balances();
    const before = screen.getByRole('button', { name: 'Month end before' });
    await app.user.click(before);
    await shows('2026-10-31');
    expect(document.activeElement).toBe(before);
    await app.user.click(screen.getByRole('button', { name: 'Month end after' }));
    await shows('2026-11-30');
    // The month still running ends today, and there is nothing after it.
    await app.user.click(screen.getByRole('button', { name: 'Month end after' }));
    await shows('2026-12-26');
    const after = screen.getByRole('button', { name: 'Month end after' });
    expect(after.getAttribute('aria-disabled')).toBe('true');
    await choose('2026-03-15');
    const today = screen.getByRole('button', { name: 'Today' });
    expect(today.getAttribute('aria-pressed')).toBe('false');
    await app.user.click(today);
    await shows('2026-12-26');
    expect(today.getAttribute('aria-pressed')).toBe('true');
  });

  it('gives the last known amount of a day not covered, with its date, and no warning', async () => {
    const app = await balances({ money: { late: true } });
    await app.user.click(screen.getByRole('button', { name: 'Today' }));
    await shows('2026-12-26');
    expect(text(net())).toContain('Net balance on 26 December');
    expect(text(net())).not.toContain('incomplete');
    expect(text(net())).not.toContain('Behind');
    // One grey sentence: the earliest day among the bank accounts.
    expect(text(net())).toContain(
      'Held in your bank accounts. Cards and loans are not in it. From statements up to 17 December.',
    );
    const bank = line('Bank accounts', /^Northway Bank, .*as of 17 Dec/);
    expect(text(bank.querySelector('.who small')!)).toBe('·· 8874 · as of 17 Dec');
    expect(bank.querySelectorAll('.who small')).toHaveLength(1);
    expect(line('Cards, not in net', /^Harbour Card, .*as of 17 Dec/)).toBeTruthy();
    expect(text(region('Cards, not in net'))).toContain('as of 17 Dec');
  });

  it('says no day where only a card is behind', async () => {
    const app = await balances();
    await app.user.click(screen.getByRole('button', { name: 'Today' }));
    await shows('2026-12-26');
    expect(line('Cards, not in net', /^Harbour Card, .*as of 17 Dec/)).toBeTruthy();
    expect(text(net())).not.toContain('incomplete');
    expect(text(net())).not.toContain('From statements');
  });

  it('says of which card no amount is known, with no card to list', async () => {
    await balances({ money: { untold: true } });
    await waitFor(() =>
      expect(text(region('Cards, not in net'))).toContain(
        'No amount is known for Harbour Card on this day.',
      ),
    );
    expect(within(region('Cards, not in net')).queryByRole('button')).toBeNull();
    expect(text(net())).toContain('No bank balance is known for this day.');
    expect(text(net())).not.toContain('Harbour Card');
  });

  it('says when an amount was worked out from payments', async () => {
    await balances();
    await choose('2026-11-12');
    await waitFor(() =>
      expect(text(region('Cards, not in net'))).toContain('worked out from payments'),
    );
  });

  it('names what has no statement this far back, and counts the rest', async () => {
    await balances();
    await choose('2025-10-31');
    await waitFor(() =>
      expect(text(net())).toContain('No balance is known for Northway Bank on this day.'),
    );
    expect(text(net())).toContain('Net balance, incomplete on 31 October 2025');
    // Said in plain grey, with no sign beside it.
    expect(net().querySelector('svg')).toBeNull();
  });

  it('says that nothing is known before any statement', async () => {
    await balances();
    await choose('2025-05-31');
    await waitFor(() => expect(text(net())).toContain('No bank balance is known for this day.'));
    expect(text(net())).toContain('Not known');
    expect(screen.queryByRole('region', { name: 'Bank accounts' })).toBeNull();
  });

  it('shows one bill of two cards as one row, and asks which card to list', async () => {
    const app = await balances({ money: { shared: true } });
    const row = () =>
      line('Cards, not in net', /^Northway RuPay and Northway Signature, .*Choose a card/);
    expect(text(row())).toContain('·· 6619 and ·· 6602, one bill');
    await app.user.click(row());
    await app.user.click(
      within(dialog('Which card')).getByRole('button', { name: /^Northway Signature/ }),
    );
    await shownList();
    expect(screen.getByRole('button', { name: 'Remove filter Northway Signature' })).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Remove filter Up to 30 Nov' })).toBeTruthy();
    await waitFor(() => expect(text(listed())).toContain('as cards share this bill'));
    expect(within(listed()).queryByText('Owed')).toBeNull();
  });

  it('keeps accounts long silent in one quiet row, listed in a dialog', async () => {
    const app = await balances({ money: { old: true } });
    const row = screen.getByRole('button', { name: /^Older accounts, not in net/ });
    expect(text(row)).toContain('1');
    expect(screen.queryByText('Quayside Savings')).toBeNull();
    await app.user.click(row);
    const older = dialog('Older accounts');
    expect(text(older)).toContain('more than 60 days');
    await app.user.click(within(older).getByRole('button', { name: /^Quayside Savings/ }));
    await waitFor(() => expect(listed()).toBeTruthy());
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(screen.getByRole('button', { name: 'Remove filter Quayside Savings' })).toBeTruthy();
  });

  it('opens an account’s list up to the day, and Back returns to the day', async () => {
    const app = await balances({ device: android }, 390);
    await choose('2026-10-31');
    await app.user.click(line('Bank accounts', /^Harbour Bank/));
    await shownList();
    expect(screen.getByRole('button', { name: 'Remove filter Up to 31 Oct' })).toBeTruthy();
    await waitFor(() => expect(text(listed())).toContain('Balance ₹'));
    expect(text(listed())).toContain('October 2026');
    expect(text(listed())).not.toContain('November 2026');
    await waitFor(() => expect(document.activeElement?.matches('.tx-row .hit')).toBe(true));
    await back();
    await waitFor(() => expect(net()).toBeTruthy());
    await shows('2026-10-31');
  });

  it('keeps what was seen on a phone when the Mac is away, and says what was not', async () => {
    const app = await balances({ device: companion }, 390);
    await shows('2026-11-30');
    app.engine.stop();
    await waitFor(() => expect(screen.getByText(/Your Mac is not answering/)).toBeTruthy());
    expect(text(net())).toContain(rupees(says(app, '2026-11-30').net!));
    await fireEvent.change(field(), { target: { value: '2026-04-15' } });
    await waitFor(() => expect(screen.getByText('That is not in the saved copy.')).toBeTruthy());
    expect(field().value).toBe('2026-04-15');
    expect(screen.queryByRole('region', { name: /^Net balance on / })).toBeNull();
  });
});

describe('the Net balance tile', () => {
  const tile = () => screen.queryByRole('region', { name: 'Net balance' });

  it('stands beside Money in and opens Balances on that day, and Back returns', async () => {
    const app = await open({ device: android }, 390);
    const said = says(app, '2026-11-30');
    const button = within(tile()!).getByRole('button', {
      name: `Net balance, 30 Nov, ${rupees(said.net!)}. Open Balances`,
    });
    expect(within(tile()!).getByRole('group', { name: 'Net balance by month' })).toBeTruthy();
    await app.user.click(button);
    await shows('2026-11-30');
    await waitFor(() => expect(document.activeElement).toBe(tab('Balances')));
    await back();
    await waitFor(() => expect(region('Where it went')).toBeTruthy());
  });

  it('is not there where nothing is known', async () => {
    await open({ money: { untold: true } });
    expect(region('Money in')).toBeTruthy();
    expect(tile()).toBeNull();
  });
});

describe('the list of any days', () => {
  async function list(options: FakeOptions = {}, width = 1440) {
    const app = await open(options, width);
    await place(app, 'Transactions');
    await shownList();
    return app;
  }
  const monthChip = (name: string | RegExp) =>
    within(screen.getByRole('group', { name: 'Filters' })).getByRole('button', { name });
  async function between(app: App, from: string, to: string) {
    await app.user.click(monthChip(/^November/));
    const month = () => dialog('Month');
    await fireEvent.input(within(month()).getByLabelText('From'), { target: { value: from } });
    await fireEvent.input(within(month()).getByLabelText('To'), { target: { value: to } });
    await app.user.click(within(month()).getByRole('button', { name: 'Show' }));
  }
  const asked = (app: App) =>
    app.engine.calls
      .filter((c) => (c.params as { name?: string })?.name === 'transactions')
      .map((c) => (c.params as { input: Record<string, string> }).input)
      .at(-1)!;

  it('takes From and To, says them on the chip, and goes back to the month', async () => {
    const app = await list();
    await between(app, '2026-10-05', '2026-11-10');
    await waitFor(() => expect(asked(app)).toMatchObject({ from: '2026-10-05', to: '2026-11-10' }));
    expect(asked(app).month).toBeUndefined();
    await waitFor(() => expect(monthChip('5 Oct to 10 Nov')).toBeTruthy());
    expect(text(listed())).toContain('October 2026');
    await app.user.click(monthChip('Remove filter 5 Oct to 10 Nov'));
    await waitFor(() => expect(asked(app)).toMatchObject({ month: '2026-11' }));
    await waitFor(() => expect(document.activeElement).toBe(monthChip(/^November/)));
  });

  it('refuses dates the wrong way round, and neither', async () => {
    const app = await list();
    await between(app, '2026-11-10', '2026-11-01');
    expect(text(dialog('Month'))).toContain('From is after To.');
    for (const name of ['From', 'To'])
      await fireEvent.input(within(dialog('Month')).getByLabelText(name), {
        target: { value: '' },
      });
    await app.user.click(within(dialog('Month')).getByRole('button', { name: 'Show' }));
    expect(text(dialog('Month'))).toContain('Choose a From or a To date.');
  });

  it('searches through everything, whatever the dates', async () => {
    const app = await list();
    await between(app, '2026-11-01', '2026-11-10');
    await app.user.click(screen.getByRole('searchbox', { name: 'Search all transactions' }));
    await app.user.paste('headphones');
    await waitFor(() => expect(text(listed())).toContain('1 payment'));
    expect(asked(app).from).toBeUndefined();
    expect(asked(app).to).toBeUndefined();
  });

  it('closes each day with the balance of one account, or with Net balance for all', async () => {
    const app = await list();
    const chips = () => [...listed().querySelectorAll('.tx-dbal')].map(text);
    const month = () => app.engine.money.query('transactions', { month: '2026-11' }) as MoneyList;
    expect(chips()).toHaveLength(month().days.length);
    expect(text(listed().querySelector('.tx-day')!)).toContain(
      `Net balance ${rupees(month().days[0]!.net!.amount!)}`,
    );
    await app.user.click(monthChip('Account'));
    await app.user.click(within(dialog('Account')).getByRole('button', { name: 'Harbour Bank' }));
    const one = () =>
      app.engine.money.query('transactions', { month: '2026-11', account: 'abank' }) as MoneyList;
    await waitFor(() =>
      expect(text(listed().querySelector('.tx-day')!)).toContain(
        `Balance ${rupees(one().days[0]!.balance!.amount)}`,
      ),
    );
    expect(chips().join()).not.toContain('Net balance');
    // Money out is said as such, apart from the balance.
    expect(text(listed())).toContain(' out');
    await app.user.click(monthChip('In and out'));
    await app.user.click(within(dialog('In and out')).getByRole('button', { name: 'Money out' }));
    await waitFor(() => expect(chips()).toHaveLength(0));
  });

  it('has no chip while something else narrows the list', async () => {
    const app = await list();
    await app.user.click(screen.getByRole('searchbox', { name: 'Search all transactions' }));
    await app.user.paste('headphones');
    await waitFor(() => expect(text(listed())).toContain('1 payment'));
    expect(listed().querySelector('.tx-dbal')).toBeNull();
  });

  it('calls a card’s day what was owed', async () => {
    const app = await list();
    await app.user.click(monthChip('Account'));
    await app.user.click(within(dialog('Account')).getByRole('button', { name: 'Harbour Card' }));
    await waitFor(() => expect(text(listed().querySelector('.tx-day')!)).toContain('Owed '));
  });

  const pane = () => region('Selected payment');
  const fact = (name: string) =>
    [...pane().querySelectorAll('.tx-facts > div')]
      .map(text)
      .find((t) => t.trim().startsWith(name));
  const rowOf = async (app: App, name: RegExp) =>
    app.user.click(within(listed()).getAllByRole('button', { name })[0]!);
  const shownRow = (app: App) => {
    const id = listed()
      .querySelector('.tx-row.on')!
      .getAttribute('data-key')!
      .replace('money:', '');
    return app.engine.money.query('transaction', { id }) as MoneyTransaction;
  };

  it('says the account’s balance after a payment, and Net balance at the end of its day', async () => {
    const app = await list();
    await rowOf(app, /^Maple Residency/);
    await waitFor(() => expect(fact('Harbour Bank after this payment')).toBeTruthy());
    const t = shownRow(app);
    expect(fact('Harbour Bank after this payment')).toContain(rupees(t.after!.amount));
    const day = dayLong(t.net!.day, '2026-12-26');
    expect(fact(`Net balance, end of ${day}`)).toContain(rupees(t.net!.amount!));
    expect(text(pane())).not.toContain('incomplete');
  });

  it('says owed after a payment to a loan', async () => {
    const app = await list();
    // The fake has no payment inside a loan account, so one is answered as if it were.
    const money = app.engine.money;
    const real = money.query.bind(money);
    vi.spyOn(money, 'query').mockImplementation((name, input) => {
      const answer = real(name, input);
      if (name !== 'transaction') return answer;
      return {
        ...(answer as MoneyTransaction),
        accountName: 'Northway Loan',
        after: { amount: 1_000_00, owed: true, workedOut: false },
      };
    });
    await rowOf(app, /^Maple Residency/);
    await waitFor(() => expect(fact('Northway Loan, owed after this payment')).toContain('₹1,000'));
  });

  it('gives a card only the Net balance line', async () => {
    const app = await list();
    await rowOf(app, /^(Cedar Electronics|Loom and)/);
    await waitFor(() => expect(text(pane())).toContain('Harbour Card, ending'));
    expect(text(pane())).not.toContain('after this');
    expect(fact('Net balance, end of')).toBeTruthy();
  });

  it('says incomplete beside a Net balance a bank is behind for', async () => {
    const app = await open({ money: { late: true } });
    const chart = screen.getByRole('group', { name: 'Spent in each month, by category' });
    await app.user.click(within(chart).getByRole('button', { name: /^December 2026/ }));
    await waitFor(() => expect(region('Spent in December')).toBeTruthy());
    await place(app, 'Transactions');
    await shownList();
    expect(text(listed().querySelector('.tx-dbal')!)).toContain('Net balance, incomplete');
    await app.user.click(listed().querySelector<HTMLElement>('.tx-row .hit')!);
    await waitFor(() => expect(fact('Net balance, end of')).toContain('incomplete'));
  });
});
