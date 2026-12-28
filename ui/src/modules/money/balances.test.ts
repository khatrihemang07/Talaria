/** The four places, what was held and owed on a day, and lists of days, as the user presses them. */
import { fireEvent, screen, waitFor, within } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { FakeOptions } from '../../test/fake-engine';
import { dialog, places, renderApp } from '../../test/render';
import { rupees } from './format';
import type { MoneyBalances } from './types';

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

  it('gives the last known amount of a day not covered, with its date, and names it', async () => {
    const app = await balances({ money: { late: true } });
    await app.user.click(screen.getByRole('button', { name: 'Today' }));
    await shows('2026-12-26');
    expect(text(net())).toContain('Net balance, incomplete on 26 December');
    // A card as far behind is not named: it is not in net.
    expect(text(net())).toContain('Behind: Northway Bank.');
    expect(line('Cards, not in net', /^Harbour Card, .*last known 17 Dec/)).toBeTruthy();
    expect(text(region('Cards, not in net'))).toContain('Last known 17 Dec');
  });

  it('does not call net incomplete for a card that is behind', async () => {
    const app = await balances();
    await app.user.click(screen.getByRole('button', { name: 'Today' }));
    await shows('2026-12-26');
    expect(line('Cards, not in net', /^Harbour Card, .*last known 17 Dec/)).toBeTruthy();
    expect(text(net())).not.toContain('incomplete');
    expect(text(net())).not.toContain('Behind');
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

  it('closes each day with the balance, for one account alone', async () => {
    const app = await list();
    const balanced = () => listed().querySelectorAll('.tx-dbal').length;
    expect(balanced()).toBe(0);
    await app.user.click(monthChip('Account'));
    await app.user.click(within(dialog('Account')).getByRole('button', { name: 'Harbour Bank' }));
    await waitFor(() => expect(balanced()).toBeGreaterThan(3));
    const day = listed().querySelector('.tx-day')!;
    const said = app.engine.money.query('transactions', {
      month: '2026-11',
      account: 'abank',
    }) as { days: { balance: { amount: number } }[] };
    expect(text(day)).toContain(`Balance ${rupees(said.days[0]!.balance.amount)}`);
    // Money out is said as such, apart from the balance.
    expect(text(listed())).toContain(' out');
    await app.user.click(monthChip('In and out'));
    await app.user.click(within(dialog('In and out')).getByRole('button', { name: 'Money out' }));
    await waitFor(() => expect(balanced()).toBe(0));
  });

  it('calls a card’s day what was owed', async () => {
    const app = await list();
    await app.user.click(monthChip('Account'));
    await app.user.click(within(dialog('Account')).getByRole('button', { name: 'Harbour Card' }));
    await waitFor(() => expect(text(listed().querySelector('.tx-day')!)).toContain('Owed '));
  });

  it('says what a bank or a loan printed after a payment, and nothing for a card', async () => {
    const app = await list();
    await app.user.click(within(listed()).getAllByRole('button', { name: /^Maple Residency/ })[0]!);
    const pane = () => region('Selected payment');
    await waitFor(() => expect(text(pane())).toContain('Balance after'));
    await app.user.click(
      within(listed()).getAllByRole('button', { name: /^(Cedar Electronics|Loom and)/ })[0]!,
    );
    await waitFor(() => expect(text(pane())).toContain('Harbour Card, ending'));
    expect(text(pane())).not.toContain('after');
  });
});
