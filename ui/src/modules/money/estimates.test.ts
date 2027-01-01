/** PhonePe's payments, and a balance after every transaction: what is estimated says so. */
import { screen, waitFor, within } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';
import type { FakeOptions } from '../../test/fake-engine';
import { dialog, places, renderApp } from '../../test/render';
import { rupees } from './format';
import type { MoneyBalances } from './types';

type App = Awaited<ReturnType<typeof renderApp>>;

const text = (el: Element) => el.textContent?.replace(/\s+/g, ' ') ?? '';
const region = (name: string | RegExp) => screen.getByRole('region', { name });
const tabs = () => screen.getByRole('radiogroup', { name: 'Transactions' });
const tab = (name: string) => within(tabs()).getByRole('radio', { name });

async function open(place: string, options: FakeOptions = {}, width = 1440) {
  const app = await renderApp({ modules: ['money'], money: {}, ...options }, width);
  await app.user.click(within(places()).getByRole('button', { name: /^Transactions/ }));
  await waitFor(() => expect(tabs()).toBeTruthy());
  await app.user.click(tab(place));
  return app;
}
const list = async (options: FakeOptions = {}) => {
  const app = await open('Transactions', options);
  await waitFor(() => expect(region('Transactions').querySelector('[data-key]')).toBeTruthy());
  return app;
};
const rows = (name: string) =>
  [...region('Transactions').querySelectorAll<HTMLElement>('.tx-row')].filter((r) =>
    text(r).includes(name),
  );
const dayRows = (day: string, account: string) =>
  [...region('Transactions').querySelectorAll<HTMLElement>(`[data-day="${day}"] .tx-row`)].filter(
    (r) => text(r.querySelector('.tx-acct')!).startsWith(account),
  );
const held = (row: Element) => text(row.querySelector('.tx-acct small')!);
const pane = () => region('Selected payment');
/** Presses the row and waits for the panel to be of it. */
async function press(app: App, row: HTMLElement, said: string) {
  await app.user.click(row.querySelector<HTMLElement>('.hit')!);
  await waitFor(() => expect(text(pane())).toContain(said));
}
const fact = (name: string) =>
  text(within(pane()).getByText(name, { selector: 'dt' }).nextElementSibling!);

/** What stands beneath a fact's amount. */
const fact2 = (name: string) =>
  text(within(pane()).getByText(name, { selector: 'dt' }).parentElement!.querySelector('dd + dd')!);

describe('a balance in the list', () => {
  it('has “≈” past what the card’s statements cover, and “about” for a screen reader', async () => {
    await list();
    const [after] = dayRows('2026-12-23', 'Harbour Card');
    expect(held(after!)).toMatch(/^≈ −₹[\d,.]+about −₹[\d,.]+$/);
    const [before] = dayRows('2026-12-16', 'Harbour Card');
    expect(held(before!)).toMatch(/^−₹[\d,.]+$/);
  });

  it('is above nothing on a card paid more than it was owed', async () => {
    const app = await list({ money: { credit: true } });
    await app.user.click(tab('Accounts'));
    await waitFor(() => expect(region('Cards')).toBeTruthy());
    await app.user.click(screen.getByRole('button', { name: 'Accounts in Harbour Credit Cards' }));
    const members = screen.getByRole('group', { name: 'Harbour Credit Cards' });
    expect(text(members)).toMatch(/≈ ₹[\d,.]+ in credit/);
  });
});

describe('a payment in the panel', () => {
  it('says the balance after, whom the card shares it with, and After cards', async () => {
    const app = await list();
    const gold = dayRows('2026-12-06', 'Harbour Gold')[0]!;
    await press(app, gold, 'Harbour Gold, ending 7702');
    expect(fact('Balance after')).toMatch(/^−₹[\d,.]+$/);
    expect(fact2('Balance after')).toBe('with Harbour Platinum');
    expect(fact('Net balance that day')).toMatch(/^₹[\d,.]+$/);
    // Beneath the amount, without the word on what it is: the facts stay one line each.
    const under = fact2('Net balance that day');
    expect(under).toMatch(/^After cards /);
    expect(under).not.toContain('taken off');
  });

  it.each([
    ['2026-12-22', 'From PhonePe. No statement covers this day yet.'],
    ['2026-12-14', 'From PhonePe. The statement for this day does not list it.'],
  ])('of %s says that only PhonePe tells of it', async (day, said) => {
    const app = await list({ money: { phonepe: true } });
    const ferry = rows('Harbour Ferry').find((r) => r.closest(`[data-day="${day}"]`))!;
    await press(app, ferry, 'Harbour Ferry');
    expect(text(pane())).toContain(said);
  });

  it('says nothing of where it came from where a statement tells of it', async () => {
    const app = await list({ money: { phonepe: true } });
    await press(app, rows('Maple Residency')[0]!, 'Harbour Bank, ending 4021');
    expect(text(pane())).not.toContain('From PhonePe');
  });

  it('says a payment’s time in hours and minutes', async () => {
    const app = await list();
    const money = app.engine.money;
    const real = money.query.bind(money);
    vi.spyOn(money, 'query').mockImplementation((name, input) => {
      const answer = real(name, input);
      return name === 'transaction' ? { ...(answer as object), time: '11:19:00' } : answer;
    });
    await press(app, rows('Maple Residency')[0]!, 'Harbour Bank, ending 4021');
    expect(fact('Date')).toMatch(/2026, 11:19$/);
  });

  it('says what the other side of a transfer held after it', async () => {
    const app = await list();
    await press(app, rows('Card bill, Harbour Card')[0]!, 'Harbour Bank, ending 4021');
    expect(fact('The other side')).toBe('To Harbour Card');
    expect(fact2('The other side')).toMatch(/^≈? ?−?₹[\d,.]+.* after$/);
  });
});

describe('Accounts', () => {
  const accounts = async (options: FakeOptions = {}, width = 1440) => {
    const app = await open('Accounts', options, width);
    await waitFor(() => expect(region('Bank accounts')).toBeTruthy());
    return app;
  };
  const net = () => region(/^Net balance /);
  const row = (group: string, name: RegExp) => within(region(group)).getByRole('button', { name });

  it('has After cards under Net balance, estimated where what cards owe is', async () => {
    const app = await accounts();
    const said = app.engine.money.query('balances', {}) as MoneyBalances;
    const after = rupees(said.afterCards!.amount);
    expect(text(net())).toContain(`After cards ≈ ${after}, with what they owe taken off`);
    expect(text(net())).toContain(`After cards about ${after}`);
    // Net balance itself is of statements that cover the day.
    expect(text(net())).toContain(`Net balance today ${rupees(said.net!)}`);
  });

  it('says how far the statements go, with “≈” on the amount and what cards owe', async () => {
    await accounts();
    const cards = row('Cards', /^Harbour Credit Cards/);
    expect(text(cards)).toMatch(/≈ −₹[\d,.]+.*Statements up to 17 Dec/);
    expect(cards.getAttribute('aria-label')).toMatch(/, about ₹[\d,.]+ owed, Statements up to/);
    expect(text(region('Cards').querySelector('header')!)).toContain('≈ −₹');
    expect(text(region('Bank accounts').querySelector('header')!)).not.toContain('≈');
  });

  it('says of an account only PhonePe tells of that it has no statement', async () => {
    await accounts({ money: { phonepe: true } });
    const wallet = row('Bank accounts', /^Quayside Wallet/);
    expect(text(wallet)).toContain('No statement yet');
    // ₹2,000 in, less ₹25.
    expect(text(wallet)).toContain('≈ ₹1,975');
    expect(text(net())).toContain('≈ ₹');
  });

  it('has “≈” on an account’s page, and on the lowest of a month', async () => {
    const app = await accounts({ money: { phonepe: true } });
    await app.user.click(row('Bank accounts', /^Quayside Wallet/));
    await waitFor(() => expect(region('Lowest in each month')).toBeTruthy());
    const head = document.querySelector('.tx-ahead .held')!;
    expect(text(head)).toContain('≈ ₹1,975');
    expect(text(head)).toContain('No statement yet');
    expect(text(region('Lowest in each month'))).toContain('≈ ₹');
  });
});

describe('Analysis', () => {
  it('says After cards with Net balance, and “about” in its chart', async () => {
    const app = await open('Analysis', { money: { late: true } });
    const net = await screen.findByRole('button', { name: /^Net balance, about ₹/ });
    expect(text(net)).toMatch(/After cards ≈ ₹[\d,.]+, with what they owe taken off/);
    expect(net.getAttribute('aria-label')).toMatch(/After cards about ₹/);
    await app.user.click(screen.getByRole('radio', { name: 'Balance' }));
    const chart = await screen.findByRole('slider', { name: /^Net balance over time/ });
    expect(chart.getAttribute('aria-valuetext')).toMatch(/: about ₹/);
    chart.focus();
    await app.user.keyboard('{End}');
    await waitFor(() => expect(text(screen.getByRole('tooltip'))).toContain('≈ ₹'));
  });
});

describe('a PhonePe label with no account', () => {
  async function asked() {
    const app = await list({ money: { stops: ['phonepe'] } });
    await app.user.click(screen.getByRole('button', { name: /^Look/ }));
    const item = () => dialog('A new account');
    await waitFor(() => expect(text(item())).toContain('PhonePe calls it HARBOUR R'));
    return { app, item };
  }
  const accepted = (app: App) =>
    app.engine.calls.find(
      (c) => c.method === 'module_act' && (c.params as { name: string }).name === 'accept_account',
    )?.params;
  const choice = (item: () => HTMLElement, name: string) =>
    within(item()).getByRole('combobox', { name }) as HTMLSelectElement;

  it('may be an account already here of any kind, which brings its kind', async () => {
    const { app, item } = await asked();
    const same = choice(item, 'It is this account');
    expect([...same.options].map((o) => o.label)).toEqual(
      expect.arrayContaining(['Harbour Bank', 'Harbour Card', 'Northway Loan']),
    );
    await app.user.selectOptions(same, 'acard');
    expect(within(item()).queryByRole('textbox', { name: 'Name' })).toBeNull();
    expect(within(item()).queryByRole('combobox', { name: 'Kind' })).toBeNull();
    await app.user.click(within(item()).getByRole('button', { name: 'Accept account' }));
    await waitFor(() =>
      expect(accepted(app)).toMatchObject({
        input: { accounts: [{ id: 'n1', same: 'acard', kind: 'card' }] },
      }),
    );
  });

  it('may be a new one, with a name and a kind', async () => {
    const { app, item } = await asked();
    const name = within(item()).getByRole('textbox', { name: 'Name' });
    await app.user.clear(name);
    await app.user.type(name, 'Quayside Card');
    await app.user.selectOptions(choice(item, 'Kind'), 'card');
    await app.user.click(within(item()).getByRole('button', { name: 'Accept account' }));
    await waitFor(() =>
      expect(accepted(app)).toMatchObject({
        input: { accounts: [{ id: 'n1', name: 'Quayside Card', kind: 'card', same: null }] },
      }),
    );
  });
});
