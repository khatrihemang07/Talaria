/** Accounts: what was held and owed on a day, as the user presses it. */
import { fireEvent, screen, waitFor, within } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import type { FakeOptions } from '../../test/fake-engine';
import { places, renderApp } from '../../test/render';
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

const tabs = () => screen.getByRole('radiogroup', { name: 'Transactions' });
const tab = (name: string) => within(tabs()).getByRole('radio', { name });
const region = (name: string | RegExp) => screen.getByRole('region', { name });
const text = (el: Element) => el.textContent?.replace(/\s+/g, ' ') ?? '';
const says = (app: App, day?: string) =>
  app.engine.money.query('balances', day ? { day } : {}) as MoneyBalances;
const field = () => screen.getByLabelText('Day') as HTMLInputElement;
const net = () => region(/^Net balance on /);
const shows = (day: string) => waitFor(() => expect(field().value).toBe(day));
const choose = async (day: string) => {
  await fireEvent.change(field(), { target: { value: day } });
  await shows(day);
};
const row = (group: string, name: RegExp) => within(region(group)).getByRole('button', { name });

async function accounts(options: FakeOptions = {}, width = 1440) {
  const app = await renderApp({ modules: ['money'], money: {}, ...options }, width);
  await app.user.click(within(places()).getByRole('button', { name: /^Transactions/ }));
  await waitFor(() => expect(tabs()).toBeTruthy());
  await app.user.click(tab('Accounts'));
  await waitFor(() => expect(net()).toBeTruthy());
  return app;
}

describe('the places', () => {
  it('are Analysis, Transactions and Accounts', async () => {
    await accounts();
    expect(within(tabs()).getAllByRole('radio').map(text)).toEqual(
      ['Analysis', 'Transactions', 'Accounts'].map((n) => expect.stringContaining(n)),
    );
  });
});

describe('Accounts', () => {
  it('opens on today, with net, its sentence and a line over twelve months', async () => {
    const app = await accounts();
    await shows('2026-12-26');
    const said = says(app);
    expect(text(net())).toContain('Net balance today');
    expect(text(net())).toContain(rupees(said.net!));
    expect(text(net())).toContain('Held in your bank accounts. Cards and loans are not in it.');
    expect(
      screen.getByRole('slider', { name: /^Net balance over the last twelve months/ }),
    ).toBeTruthy();
  });

  it('lists bank accounts, cards and loans, with what is owed as a minus', async () => {
    await accounts();
    expect(text(row('Bank accounts', /^Harbour Bank, ending 4021/))).toContain('·· 4021');
    expect(text(row('Cards', /^Harbour Credit Cards/))).toContain('−₹');
    expect(text(row('Loans', /^Northway Loan/))).toContain('−₹');
  });

  it('steps between month ends and to today, keeping the keyboard', async () => {
    const app = await accounts();
    const before = screen.getByRole('button', { name: 'Month end before' });
    await app.user.click(before);
    await shows('2026-11-30');
    expect(document.activeElement).toBe(before);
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

  it('refuses a day that is yet to come', async () => {
    await accounts();
    await fireEvent.change(field(), { target: { value: '2027-03-01' } });
    expect(text(document.querySelector('.tx-when .err')!)).toBe('Balances go up to today.');
    expect(field().value).toBe('2026-12-26');
  });

  it('gives the last known amount of a day not covered, with its date', async () => {
    await accounts({ money: { late: true } });
    expect(text(net())).toContain('Statements go up to 17 December, and the rest is estimated.');
    expect(text(net())).not.toContain('incomplete');
    expect(text(row('Bank accounts', /^Northway Bank/))).toContain('Statements up to 17 Dec');
  });

  it('says of which card no amount is known', async () => {
    await accounts({ money: { untold: true } });
    await waitFor(() => expect(text(region('Cards'))).toContain('No amount is known for'));
    expect(text(net())).toContain('No bank balance is known for this day.');
  });

  it('names what has no statement this far back, and counts the rest', async () => {
    await accounts();
    await choose('2025-10-31');
    await waitFor(() =>
      expect(text(net())).toContain('No balance is known for Northway Bank on this day.'),
    );
    expect(text(net())).toContain('Net balance, incomplete on 31 October 2025');
  });

  it('lists accounts long silent last', async () => {
    await accounts({ money: { old: true } });
    expect(text(region('Older accounts'))).toContain(
      'Its statements stopped more than 60 days before this day. It is not in net.',
    );
    expect(row('Older accounts', /^Quayside Savings/)).toBeTruthy();
  });

  it('keeps what was seen on a phone when the Mac is away, and says what was not', async () => {
    const app = await accounts({ device: companion }, 390);
    await shows('2026-12-26');
    const held = says(app).net!;
    app.engine.stop();
    await waitFor(() => expect(screen.getByText(/Your Mac is not answering/)).toBeTruthy());
    expect(text(net())).toContain(rupees(held));
    await fireEvent.change(field(), { target: { value: '2026-04-15' } });
    await waitFor(() => expect(screen.getByText('That is not in the saved copy.')).toBeTruthy());
    expect(field().value).toBe('2026-04-15');
    expect(screen.queryByRole('region', { name: /^Net balance on / })).toBeNull();
  });

  it('says on a phone too that statements are missing', async () => {
    await accounts({ device: android }, 390);
    expect(text(row('Bank accounts', /^Northway Bank/))).toContain('Statements missing');
  });

  it('unfolds a group’s cards under their bills, the older ones behind a press', async () => {
    const app = await accounts();
    const unfold = () => screen.getByRole('button', { name: 'Accounts in Harbour Credit Cards' });
    expect(unfold().getAttribute('aria-expanded')).toBe('false');
    await app.user.click(unfold());
    expect(unfold().getAttribute('aria-expanded')).toBe('true');
    const members = screen.getByRole('group', { name: 'Harbour Credit Cards' });
    expect(text(members)).toContain('One bill');
    expect(text(members)).toContain('Own bill');
    const older = within(members).getByRole('button', { name: /^1 older card/ });
    expect(text(older)).toContain('not used since September 2025');
    const count = within(members).getAllByRole('button').length;
    await app.user.click(older);
    expect(within(members).getAllByRole('button')).toHaveLength(count + 1);
    // Another place and back: still unfolded.
    await app.user.click(tab('Analysis'));
    await app.user.click(tab('Accounts'));
    await waitFor(() => expect(unfold().getAttribute('aria-expanded')).toBe('true'));
  });
});
