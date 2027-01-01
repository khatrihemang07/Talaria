/** The page of one account or group: how it is reached and left, and renamed. */
import { screen, waitFor, within } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';
import type { FakeOptions } from '../../test/fake-engine';
import { places, renderApp } from '../../test/render';

type App = Awaited<ReturnType<typeof renderApp>>;

const android = { platform: 'android' as const };
const text = (el: Element) => el.textContent?.replace(/\s+/g, ' ') ?? '';
const tabs = () => screen.getByRole('radiogroup', { name: 'Transactions' });
const tab = (name: string) => within(tabs()).getByRole('radio', { name });
const region = (name: string | RegExp) => screen.getByRole('region', { name });
const back = async () => {
  window.talaria?.handleBack();
  await new Promise((r) => setTimeout(r, 0));
};

async function accounts(options: FakeOptions = {}, width = 1440) {
  const app = await renderApp({ modules: ['money'], money: {}, ...options }, width);
  await app.user.click(within(places()).getByRole('button', { name: /^Transactions/ }));
  await waitFor(() => expect(tabs()).toBeTruthy());
  await app.user.click(tab('Accounts'));
  await waitFor(() => expect(region('Bank accounts')).toBeTruthy());
  return app;
}
const title = (name: string) => screen.getByRole('heading', { level: 2, name });
async function page(app: App, row: RegExp, name: string) {
  await app.user.click(screen.getByRole('button', { name: row }));
  await waitFor(() => expect(title(name)).toBeTruthy());
}
const bank = (app: App) => page(app, /^Harbour Bank, /, 'Harbour Bank');
const field = () => screen.getByRole('textbox', { name: 'Name' }) as HTMLInputElement;
async function rename(app: App, kind: 'account' | 'group', typed: string) {
  await app.user.click(screen.getByRole('button', { name: `Rename ${kind}` }));
  await app.user.clear(field());
  if (typed) await app.user.type(field(), typed);
  await app.user.keyboard('{Enter}');
}

describe('an account’s page', () => {
  it('says what it is, shows its parts and its own transactions', async () => {
    const app = await accounts();
    await bank(app);
    expect(document.body.textContent).toContain('Bank account ·· 4021. Statements from');
    expect(region('Balance')).toBeTruthy();
    expect(region('In and out by month')).toBeTruthy();
    expect(region('Where it goes')).toBeTruthy();
    await waitFor(() => expect(region('Transactions')).toBeTruthy());
    expect(screen.getByRole('heading', { name: 'All transactions of this account' })).toBeTruthy();
  });

  it('returns to Accounts by its button and by system Back', async () => {
    const app = await accounts({ device: android }, 390);
    await bank(app);
    await app.user.click(screen.getByRole('button', { name: 'Accounts' }));
    await waitFor(() => expect(region('Bank accounts')).toBeTruthy());
    await bank(app);
    await back();
    await waitFor(() => expect(region('Bank accounts')).toBeTruthy());
  });

  it('leaves the list in Transactions narrowed as it was', async () => {
    const app = await accounts();
    await app.user.click(tab('Transactions'));
    const search = () => screen.getByRole('searchbox', { name: 'Search all transactions' });
    await waitFor(() => expect(search()).toBeTruthy());
    await app.user.type(search(), 'rent');
    await app.user.click(tab('Accounts'));
    await waitFor(() => expect(region('Bank accounts')).toBeTruthy());
    await bank(app);
    await waitFor(() => expect((search() as HTMLInputElement).value).toBe(''));
    await app.user.click(screen.getByRole('button', { name: 'Accounts' }));
    await app.user.click(tab('Transactions'));
    await waitFor(() => expect((search() as HTMLInputElement).value).toBe('rent'));
  });

  it('opened from a payment, goes Back to that list as it was', async () => {
    const app = await accounts({ device: android }, 1440);
    await app.user.click(tab('Transactions'));
    const search = () =>
      screen.getByRole('searchbox', { name: 'Search all transactions' }) as HTMLInputElement;
    await waitFor(() => expect(search()).toBeTruthy());
    await app.user.type(search(), 'Maple');
    const list = () => region('Transactions');
    await waitFor(() => expect(list().querySelector('[data-key] .hit')).toBeTruthy());
    await app.user.click(list().querySelector<HTMLElement>('[data-key] .hit')!);
    await app.user.click(await screen.findByRole('button', { name: /^Harbour Bank, ending/ }));
    await waitFor(() => expect(title('Harbour Bank')).toBeTruthy());
    await back();
    await waitFor(() => expect(screen.queryByRole('heading', { level: 2 })).toBeNull());
    expect(tab('Transactions').getAttribute('aria-checked')).toBe('true');
    await waitFor(() => expect(search().value).toBe('Maple'));
  });

  it('says of a card on a shared bill whose bill the amount is', async () => {
    const app = await accounts();
    await app.user.click(screen.getByRole('button', { name: 'Accounts in Harbour Credit Cards' }));
    const members = screen.getByRole('group', { name: 'Harbour Credit Cards' });
    const shared = within(members).getByText('One bill').closest('p')!.nextElementSibling!;
    await app.user.click(shared as HTMLElement);
    await waitFor(() => expect(document.body.textContent).toContain('on the bill it shares with'));
    expect(region('Bills')).toBeTruthy();
  });

  it('shows a gap in the statements', async () => {
    const app = await accounts();
    await page(app, /^Northway Bank, /, 'Northway Bank');
    expect(document.body.textContent).toContain('Nothing for March 2026');
  });

  it('goes back with a word where the account has gone', async () => {
    const app = await accounts();
    const money = app.engine.money;
    const real = money.query.bind(money);
    vi.spyOn(money, 'query').mockImplementation((name, input) => {
      if (name === 'account') throw { code: 'not_found', message: 'Gone.', details: null };
      return real(name, input);
    });
    await app.user.click(screen.getByRole('button', { name: /^Harbour Bank, / }));
    await waitFor(() =>
      expect(screen.getByText('That account is not here any more.')).toBeTruthy(),
    );
    await waitFor(() => expect(region('Bank accounts')).toBeTruthy());
  });
});

describe('renaming', () => {
  it('saves on Return and puts back on Escape, in 40 letters at most', async () => {
    const app = await accounts();
    await bank(app);
    await app.user.click(screen.getByRole('button', { name: 'Rename account' }));
    expect(field().maxLength).toBe(40);
    await app.user.keyboard('Savings{Escape}');
    expect(title('Harbour Bank')).toBeTruthy();
    await rename(app, 'account', 'Salary account');
    await waitFor(() => expect(title('Salary account')).toBeTruthy());
  });

  it('keeps what was typed where the name is refused', async () => {
    const app = await accounts();
    await bank(app);
    await rename(app, 'account', 'Northway Bank');
    await waitFor(() => expect(document.body.textContent).toContain('Not saved: “Northway Bank”'));
    expect(title('Harbour Bank')).toBeTruthy();
    expect(document.body.textContent).toContain('There is an account of that name.');
  });

  it('asks nothing of an account left empty, and gives a group its own name back', async () => {
    const app = await accounts();
    await bank(app);
    await rename(app, 'account', '');
    expect(title('Harbour Bank')).toBeTruthy();
    await app.user.click(screen.getByRole('button', { name: 'Accounts' }));
    await waitFor(() => expect(region('Cards')).toBeTruthy());
    await page(app, /^Harbour Credit Cards, /, 'Harbour Credit Cards');
    await rename(app, 'group', 'Everyday cards');
    await waitFor(() => expect(title('Everyday cards')).toBeTruthy());
    await rename(app, 'group', '');
    await waitFor(() => expect(title('Harbour Credit Cards')).toBeTruthy());
  });
});

describe('an account’s months', () => {
  it('has no key for what never happened', async () => {
    const app = await accounts();
    await page(app, /^Northway Loan, /, 'Northway Loan');
    expect(text(region('In and out by month'))).toContain('Paid');
    await app.user.click(screen.getByRole('button', { name: 'Accounts' }));
    await waitFor(() => expect(region('Bank accounts')).toBeTruthy());
    await page(app, /^Northway Bank, /, 'Northway Bank');
    expect(screen.queryByRole('region', { name: 'In and out by month' })).toBeNull();
  });
});

describe('a row of Accounts', () => {
  it('says only that statements are missing, and leaves the days to the page', async () => {
    await accounts();
    const row = screen.getByRole('button', { name: /^Northway Bank, / });
    expect(row.textContent).toContain('Statements missing');
    expect(row.textContent).not.toContain('March 2026');
    const group = screen.getByRole('button', { name: /^Harbour Credit Cards, / });
    // No settings group: its own styles would stack the arrow under the row.
    expect(group.parentElement!.classList.contains('group')).toBe(false);
  });
});

describe('narrowing the list of an account', () => {
  it('moves the page alone, never the window under it', async () => {
    const moved = vi.fn();
    Element.prototype.scrollIntoView = moved;
    const app = await accounts();
    await bank(app);
    const first = within(region('Where it goes')).getAllByRole('button')[0]!;
    await app.user.click(first);
    await waitFor(() =>
      expect(screen.getAllByRole('button', { name: /^Remove filter/ })).toBeTruthy(),
    );
    expect(moved.mock.calls.filter(([o]) => o?.block === 'start')).toEqual([]);
    // @ts-expect-error jsdom has none of its own.
    delete Element.prototype.scrollIntoView;
  });
});

describe('Back after Net balance led to Accounts', () => {
  it('goes from a page to Accounts, and from there to the payment’s list', async () => {
    const app = await accounts({ device: android }, 1440);
    await app.user.click(tab('Transactions'));
    const list = () => region('Transactions');
    await waitFor(() => expect(list().querySelector('[data-key] .hit')).toBeTruthy());
    await app.user.click(list().querySelector<HTMLElement>('[data-key] .hit')!);
    const net = await screen.findByText('Net balance that day');
    await app.user.click(net.parentElement!.querySelector('button')!);
    await waitFor(() => expect(region('Bank accounts')).toBeTruthy());
    await bank(app);
    await back();
    await waitFor(() => expect(region('Bank accounts')).toBeTruthy());
    await back();
    await waitFor(() => expect(tab('Transactions').getAttribute('aria-checked')).toBe('true'));
  });
});

describe('the day of Accounts', () => {
  const day = () => screen.getByLabelText('Day') as HTMLInputElement;
  it('reached by a link is of that visit only', async () => {
    const app = await accounts();
    const today = day().value;
    await app.user.click(tab('Analysis'));
    await app.user.click(tab('Transactions'));
    const row = await waitFor(() => document.querySelector<HTMLElement>('.tx-row .hit')!);
    await app.user.click(row);
    const line = (await screen.findByText('Net balance that day')).parentElement!;
    await app.user.click(within(line).getByRole('button'));
    await waitFor(() => expect(day().value).not.toBe(today));
    await app.user.click(tab('Accounts'));
    await waitFor(() => expect(day().value).toBe(today));
  });
});
