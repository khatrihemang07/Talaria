/** Transactions as the user sees it and presses it, against the fake engine. */
/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { FakeOptions } from '../../test/fake-engine';
import { dialog, places, renderApp, settle, waitingList } from '../../test/render';
import { aboutRupees, rupees } from './format';
import type { MoneyList, MoneyOverview, MoneyRow, MoneyTransaction } from './types';

type App = Awaited<ReturnType<typeof renderApp>>;

async function open(options: FakeOptions = {}, width = 1440): Promise<App> {
  const app = await renderApp({ modules: ['money'], money: {}, ...options }, width);
  await app.user.click(within(places()).getByRole('button', { name: /^Transactions/ }));
  await waitFor(() =>
    expect(screen.getByRole('radiogroup', { name: 'Transactions' })).toBeTruthy(),
  );
  return app;
}
const place = async (app: App, name: string) =>
  app.user.click(
    within(screen.getByRole('radiogroup', { name: 'Transactions' })).getByRole('radio', { name }),
  );
const region = (name: string | RegExp) => screen.getByRole('region', { name });
const text = (el: Element) => el.textContent?.replace(/\s+/g, ' ') ?? '';
/** Opens Groceries on Analysis, then all its payments. */
async function pressGroceries(app: App) {
  await app.user.click(await screen.findByRole('button', { name: /^Groceries, / }));
  await app.user.click(await screen.findByRole('button', { name: /All Groceries payments/ }));
}
const acts = (app: App, name: string) =>
  app.engine.calls
    .filter((c) => c.method === 'module_act' && (c.params as { name: string }).name === name)
    .map((c) => (c.params as { input: Record<string, unknown> }).input);
const undo = (app: App) => app.user.click(screen.getByRole('button', { name: 'Undo' }));

describe('amounts', () => {
  it.each([
    [21175000, '₹2,11,750'],
    [1250, '₹12.50'],
    [100000000, '₹10,00,000'],
    [-64000, '−₹640'],
  ])('writes %i paise', (paise, said) => expect(rupees(paise)).toBe(said));
  it('shows paise always in full', () => expect(rupees(64000, true)).toBe('₹640.00'));
  it('writes an average in whole rupees', () => expect(aboutRupees(10702033)).toBe('₹1,07,020'));
});

describe('Analysis, as it was left', () => {
  it('is where the user left it after being away', async () => {
    const app = await open({ modules: ['money', 'mail'] });
    await place(app, 'Analysis');
    await waitFor(() => expect(region('What repeats')).toBeTruthy());
    await app.user.click(within(places()).getByRole('button', { name: /^Home/ }));
    await app.user.click(within(places()).getByRole('button', { name: /^Transactions/ }));
    await waitFor(() => expect(region('What repeats')).toBeTruthy());
  });
});

describe('Sort payees', () => {
  const sorter = () => dialog('Sort payees');
  const line = () => screen.getByRole('button', { name: /^Sort \d+ payees/ });
  const rows = () => [...sorter().querySelectorAll<HTMLElement>('.tx-srow')];
  const named = () => rows().map((r) => r.querySelector('.who b')!.textContent!);
  const row = (name: string) => within(rows().find((r) => text(r).includes(name))!);
  const chips = (name: string) =>
    row(name)
      .getAllByRole('button')
      .map((b) => b.textContent!.trim());
  async function opened(money: FakeOptions['money'] = {}, width = 1440) {
    const app = await open({ money }, width);
    await app.user.click(line());
    await waitFor(() => expect(rows().length).toBeGreaterThan(0));
    return app;
  }

  it('lists every unplaced payee, the most paid first, with the most used to press', async () => {
    const app = await opened();
    const names = app.engine.money.query('who', null) as { names: { total: number }[] };
    expect(rows()).toHaveLength(names.names.length);
    expect(text(sorter())).toContain(`${names.names.length} left`);
    const used = (app.engine.money.query('overview', null) as MoneyOverview).used;
    const called = (ids: string[]) =>
      ids
        .slice(0, 3)
        .map(
          (id) =>
            (app.engine.money.query('overview', null) as MoneyOverview).categories.find(
              (c) => c.id === id,
            )!.name,
        );
    const person = named().find((n) => n === 'Suresh Pillai')!;
    expect(chips(person)).toEqual([
      ...called([...new Set([...used.people, ...used.all])]),
      'More…',
    ]);
  });

  it('places with one press, and takes it back in the same row', async () => {
    const app = await opened();
    const first = named()[0]!;
    const count = rows().length;
    const chip = chips(first)[0]!;
    await app.user.click(row(first).getByRole('button', { name: chip }));
    await waitFor(() => expect(row(first).getByText(/^Placed in /)).toBeTruthy());
    expect(acts(app, 'place')).toHaveLength(1);
    expect(rows()).toHaveLength(count);
    expect(text(sorter())).toContain(`${count - 1} left`);
    const back = row(first).getByRole('button', { name: `Undo placing ${first}` });
    await waitFor(() => expect(document.activeElement).toBe(back));
    await app.user.click(back);
    await waitFor(() => expect(row(first).getByRole('button', { name: chip })).toBeTruthy());
    expect(text(sorter())).toContain(`${count} left`);
  });

  it('shows shops or people alone, and searches', async () => {
    const app = await opened();
    const all = named();
    const kinds = within(sorter()).getByRole('radiogroup', { name: 'Which payees' });
    await app.user.click(within(kinds).getByRole('radio', { name: 'People' }));
    const people = named();
    await app.user.click(within(kinds).getByRole('radio', { name: 'Shops' }));
    expect([...people, ...named()].sort()).toEqual([...all].sort());
    await app.user.click(within(kinds).getByRole('radio', { name: 'All' }));
    await app.user.type(
      within(sorter()).getByRole('searchbox', { name: 'Search payees' }),
      'suresh',
    );
    expect(named()).toEqual(['Suresh Pillai']);
    await app.user.type(within(sorter()).getByRole('searchbox'), 'zz');
    expect(text(sorter())).toContain('No payee matches.');
  });

  it('chooses from every category behind More, and closes that alone by Escape', async () => {
    const app = await opened();
    const first = named()[0]!;
    const more = () => row(first).getByRole('button', { name: `More categories for ${first}` });
    const over = () => within(sorter()).queryByRole('dialog', { name: `Category for ${first}` });
    await app.user.click(more());
    await app.user.keyboard('{Escape}');
    expect(over()).toBeNull();
    expect(sorter()).toBeTruthy();
    await waitFor(() => expect(document.activeElement).toBe(more()));
    await app.user.click(more());
    await app.user.type(
      within(over()!).getByRole('searchbox', { name: 'Search categories' }),
      'loa{Enter}',
    );
    await waitFor(() => expect(row(first).getByText(/^Placed in Loans/)).toBeTruthy());
    expect(acts(app, 'place')).toMatchObject([{ category: 'loans' }]);
  });

  it('draws a thousand a part at a time, and more as asked', async () => {
    const app = await opened({ unplaced: 1000 });
    expect(rows()).toHaveLength(40);
    await app.user.click(within(sorter()).getByRole('button', { name: 'Show more' }));
    expect(rows()).toHaveLength(80);
    await app.user.type(within(sorter()).getByRole('searchbox'), 'Payee 0999');
    expect(named()).toEqual(['Payee 0999']);
  });

  it('is not there when everyone is placed', async () => {
    await open({ money: { placed: true } });
    expect(screen.queryByRole('button', { name: /^Sort \d+ payees/ })).toBeNull();
  });
});

describe('the category picker', () => {
  async function picker(width = 1440) {
    const app = await open(width < 500 ? { device: android } : {}, width);
    await place(app, 'Transactions');
    await waitFor(() => expect(region('Transactions').querySelector('[data-key]')).toBeTruthy());
    within(region('Transactions'))
      .getAllByRole('button', { name: /^Cedar Electronics|^Loom and Thread/ })[0]!
      .focus();
    await app.user.keyboard('c');
    await waitFor(() => expect(dialog(/^Category for/)).toBeTruthy());
    return app;
  }
  const box = () => dialog(/^Category for|^New category/);

  it('offers the most used first, then every category, each a choice by itself', async () => {
    await picker();
    expect(text(box())).toContain('A category alone is enough');
    const used = within(box()).getByRole('group', { name: 'Most used' });
    expect(within(used).getAllByRole('button').length).toBeGreaterThan(0);
    expect(box().querySelectorAll('.tx-branch .tx-top').length).toBeGreaterThan(5);
    const search = within(box()).getByRole('searchbox', { name: 'Search categories' });
    await waitFor(() => expect(document.activeElement).toBe(search));
  });

  it('makes a subcategory of one where it is searched for and not there', async () => {
    const app = await picker();
    await app.user.type(
      within(box()).getByRole('searchbox', { name: 'Search categories' }),
      'Gadgets{Enter}',
    );
    const name = within(box()).getByRole('textbox', { name: 'New category name' });
    expect((name as HTMLInputElement).value).toBe('Gadgets');
    await app.user.click(within(box()).getByRole('button', { name: 'In Shopping' }));
    await app.user.click(within(box()).getByRole('button', { name: 'Add' }));
    await waitFor(() =>
      expect(acts(app, 'category_save')).toMatchObject([{ name: 'Gadgets', parent: 'shopping' }]),
    );
  });
});

describe('Transactions', () => {
  async function list(options: FakeOptions = {}, width = 1440) {
    const app = await open(options, width);
    await place(app, 'Transactions');
    await waitFor(() => expect(region('Transactions').querySelector('[data-key]')).toBeTruthy());
    return app;
  }
  const pane = () => region('Selected payment');
  // Pasted, so that the list is asked for once and not at every letter.
  const search = async (app: App, words: string) => {
    await app.user.click(screen.getByRole('searchbox', { name: 'Search all transactions' }));
    await app.user.paste(words);
  };
  const row = (name: RegExp) => within(region('Transactions')).getAllByRole('button', { name })[0]!;

  const opened = () => screen.queryByRole('region', { name: 'Selected payment' });

  it('opens nothing by itself, and a panel for the row pressed', async () => {
    const app = await list();
    expect(opened()).toBeNull();
    await app.user.click(row(/^Maple Residency/));
    await waitFor(() => expect(text(pane())).toContain('₹32,000'));
    expect(text(pane())).toContain('Harbour Bank, ending 4021');
    expect(within(pane()).getByRole('group', { name: 'Maple Residency by month' })).toBeTruthy();
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it.each([
    ['the row pressed again', async (app: App) => app.user.click(row(/^Maple Residency/))],
    [
      'the cross',
      async (app: App) => app.user.click(within(pane()).getByRole('button', { name: 'Close' })),
    ],
    ['Escape', async (app: App) => app.user.keyboard('{Escape}')],
  ])('closes the panel by %s, and gives the keyboard back to the row', async (_, shut) => {
    const app = await list();
    await app.user.click(row(/^Maple Residency/));
    await waitFor(() => expect(text(pane())).toContain('₹32,000'));
    await shut(app);
    await waitFor(() => expect(opened()).toBeNull());
    await waitFor(() => expect(document.activeElement).toBe(row(/^Maple Residency/)));
  });

  it('moves by the arrows without opening, and takes an open panel along', async () => {
    const app = await list();
    const hits = () => [...region('Transactions').querySelectorAll<HTMLElement>('.tx-row .hit')];
    hits()[0]!.focus();
    await app.user.keyboard('{ArrowDown}');
    expect(document.activeElement).toBe(hits()[1]);
    expect(opened()).toBeNull();
    await app.user.keyboard('{Enter}');
    await waitFor(() => expect(pane().contains(document.activeElement)).toBe(true));
    // From the panel an arrow goes back to its row, and on from there.
    await app.user.keyboard('{ArrowDown}');
    expect(document.activeElement).toBe(hits()[1]);
    await app.user.keyboard('{ArrowDown}');
    expect(document.activeElement).toBe(hits()[2]);
    await waitFor(() => expect(hits()[2]!.getAttribute('aria-current')).toBe('true'));
  });

  it('puts the keyboard in the panel on Enter, and gives it back to the row on Escape', async () => {
    const app = await list();
    row(/^Maple Residency/).focus();
    await app.user.keyboard('{Enter}');
    const first = () => pane().querySelector('button, textarea');
    await waitFor(() => expect(document.activeElement).toBe(first()));
    await app.user.keyboard('{Escape}');
    await waitFor(() => expect(opened()).toBeNull());
    await waitFor(() => expect(document.activeElement).toBe(row(/^Maple Residency/)));
  });

  it('clears the search on Escape, then leaves the box, and stays in Transactions', async () => {
    const app = await list();
    const box = screen.getByRole('searchbox', {
      name: 'Search all transactions',
    }) as HTMLInputElement;
    await search(app, 'maple');
    await app.user.keyboard('{Escape}');
    expect(box.value).toBe('');
    expect(document.activeElement).toBe(box);
    await app.user.keyboard('{Escape}');
    expect(document.activeElement).not.toBe(box);
    expect(screen.getByRole('radio', { name: 'Transactions' }).getAttribute('aria-checked')).toBe(
      'true',
    );
  });

  it('keeps the row pressed whole in view where the panel makes the head grow', async () => {
    const app = await list();
    const open = () => !!document.querySelector('.tx-pane');
    // The head grows by 50 as the panel comes: the list and its rows begin that much lower.
    vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(function (
      this: HTMLElement,
    ) {
      const grown = open() ? 50 : 0;
      if (this.matches('.lscroll')) return { top: 150 + grown, bottom: 700 } as DOMRect;
      if (this.matches('.tx-day')) return { height: 30 } as DOMRect;
      return { top: 190 + grown, bottom: 242 + grown, height: 52 } as DOMRect;
    });
    const moved = vi.spyOn(Element.prototype, 'scrollTop', 'set');
    await app.user.click(row(/^Maple Residency/));
    // Holding it at 190 would put it under the day's heading, which ends at 230: it comes down
    // from 240 only that far, not by the 50 it moved.
    await waitFor(() => expect(moved).toHaveBeenLastCalledWith(10));
    vi.restoreAllMocks();
  });

  it('goes from the panel to the account whose page lists it without the Account chip', async () => {
    const app = await list();
    await app.user.click(row(/^Maple Residency/));
    await app.user.click(
      await within(pane()).findByRole('button', { name: 'Harbour Bank, ending 4021' }),
    );
    await waitFor(() =>
      expect(
        (screen.getByRole('radio', { name: 'Accounts' }) as HTMLElement).getAttribute(
          'aria-checked',
        ),
      ).toBe('true'),
    );
    await waitFor(() => expect(text(region('Transactions'))).toContain('balance after'));
    const filters = screen.getByRole('group', { name: 'Filters' });
    expect(within(filters).queryByRole('button', { name: /Account|Harbour/ })).toBeNull();
    expect(region('Transactions').querySelector('.tx-acct .tx-cut')).toBeNull();
  });

  /** The chips of the list's filters, which the month bar is no part of. */
  const chip = (name: string) =>
    within(screen.getByRole('group', { name: 'Filters' })).getByRole('button', { name });
  const bar = () => screen.getByRole('group', { name: 'Month' });

  it('says the month in view over the list, and jumps to one not yet listed', async () => {
    const app = await list({ money: { page: 20 } });
    expect(text(bar())).toMatch(/December 2026.*₹[\d,.]+ spent.*\d+ payments/);
    await app.user.click(within(bar()).getByRole('button', { name: 'December 2026' }));
    await app.user.click(within(dialog('Months')).getByRole('button', { name: /^August 2026/ }));
    await waitFor(() => expect(text(bar())).toContain('August 2026'));
    const first = region('Transactions').querySelector<HTMLElement>('[data-day]')!;
    expect(first.dataset.day).toMatch(/^2026-08/);
    // The newer days are a press away, and the arrow goes back to them all.
    await app.user.click(
      within(region('Transactions')).getByRole('button', { name: 'Show newer' }),
    );
    await waitFor(() =>
      expect(
        region('Transactions').querySelector<HTMLElement>('[data-day]')!.dataset.day! > '2026-09',
      ).toBe(true),
    );
  });

  it('puts a month jumped to at the top, with the way to newer days out of sight above', async () => {
    const app = await list({ money: { page: 20 } });
    // The days begin 70px down the list, under the button for newer ones.
    vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(function (
      this: HTMLElement,
    ) {
      return { top: this.dataset.day ? 100 : 30, bottom: 0 } as DOMRect;
    });
    const moved = vi.spyOn(Element.prototype, 'scrollTop', 'set');
    await app.user.click(within(bar()).getByRole('button', { name: 'Older month' }));
    await waitFor(() => expect(text(bar())).toContain('November 2026'));
    await waitFor(() => expect(moved).toHaveBeenLastCalledWith(70));
    vi.restoreAllMocks();
  });

  it('steps a month older and back to the newest', async () => {
    const app = await list({ money: { page: 20 } });
    await app.user.click(within(bar()).getByRole('button', { name: 'Older month' }));
    await waitFor(() => expect(text(bar())).toContain('November 2026'));
    await app.user.click(within(bar()).getByRole('button', { name: 'Newer month' }));
    await waitFor(() => expect(text(bar())).toContain('December 2026'));
    await waitFor(() =>
      expect(
        within(region('Transactions')).queryByRole('button', { name: 'Show newer' }),
      ).toBeNull(),
    );
  });

  it('narrows to days typed under Dates, and a cross brings every day back', async () => {
    const app = await list();
    await app.user.click(chip('Dates'));
    const days = () => screen.getByRole('dialog', { name: 'Dates' });
    await app.user.type(within(days()).getByRole('textbox', { name: 'From' }), 'aug 2026{Enter}');
    await app.user.type(within(days()).getByRole('textbox', { name: 'To' }), 'aug 2026{Enter}');
    await waitFor(() => expect(text(bar())).toContain('August 2026'));
    await app.user.click(screen.getByRole('button', { name: 'Remove filter 1 Aug to 31 Aug' }));
    await waitFor(() => expect(text(bar())).toContain('December 2026'));
  });

  it('offers a group, with its accounts beneath it', async () => {
    const app = await list();
    await app.user.click(chip('Account'));
    const under = [...dialog('Account').querySelectorAll('.nav.under')].map(text);
    expect(under.length).toBeGreaterThan(1);
  });

  it('says on a row the account and what it held after', async () => {
    await list();
    const held = row(/^Maple Residency/)
      .closest('.tx-row')!
      .querySelector('.tx-acct')!;
    expect(text(held)).toMatch(/Harbour Bank ?₹[\d,.]+/);
  });

  it('leaves out a sum of nothing spent', async () => {
    await list({ money: {} });
    await waitFor(() => expect(text(bar())).toContain('spent'));
    cleanup();
    const app = await open();
    const money = app.engine.money;
    const real = money.query.bind(money);
    vi.spyOn(money, 'query').mockImplementation((name, input) => {
      const answer = real(name, input);
      if (name !== 'transactions') return answer;
      const l = answer as MoneyList;
      return { ...l, months: l.months.map((m) => ({ ...m, spent: 0 })) };
    });
    await place(app, 'Transactions');
    await waitFor(() => expect(text(bar())).toContain('payments'));
    expect(text(bar())).not.toContain('spent');
    vi.restoreAllMocks();
  });

  it('says in the panel the balance after, and Net balance that day, which opens Accounts', async () => {
    const app = await list();
    await app.user.click(row(/^Maple Residency/));
    await waitFor(() => expect(text(pane())).toMatch(/Balance after ?₹[\d,]+/));
    await app.user.click(
      within(pane().querySelector<HTMLElement>('.tx-facts')!).getByRole('button', { name: /^₹/ }),
    );
    await waitFor(() =>
      expect(screen.getByRole('radio', { name: 'Accounts' }).getAttribute('aria-checked')).toBe(
        'true',
      ),
    );
  });

  it('says Net balance with “≈” on the days past a bank’s statements', async () => {
    const app = await list({ money: { late: true } });
    const blocks = [...region('Transactions').querySelectorAll<HTMLElement>('[data-day]')];
    const net = (b: HTMLElement) => text(b.querySelector('.tx-dnet')!);
    const after = blocks.find((b) => b.dataset.day! > '2026-12-17' && b.querySelector('.tx-row'))!;
    expect(net(after)).toMatch(/^Net balance ≈ ₹[\d,.]+about ₹[\d,.]+$/);
    const covered = blocks.find((b) => b.dataset.day! <= '2026-12-17')!;
    expect(net(covered)).toMatch(/^Net balance ₹[\d,.]+$/);
    await app.user.click(after.querySelector<HTMLElement>('.tx-row .hit')!);
    await waitFor(() => expect(text(pane())).toMatch(/Net balance that day ?≈ ₹[\d,.]+/));
    expect(text(pane())).not.toContain('not every bank is in it');
  });

  it('leaves out of a day a Net balance that a bank is missing from', async () => {
    const app = await list();
    // Northway Bank's statements begin in January.
    await app.user.click(within(bar()).getByRole('button', { name: 'December 2026' }));
    await app.user.click(within(dialog('Months')).getByRole('button', { name: /^October 2025/ }));
    await waitFor(() => expect(text(bar())).toContain('October 2025'));
    const first = region('Transactions').querySelector<HTMLElement>('[data-day]')!;
    expect(first.querySelector('.tx-dnet')).toBeNull();
    await app.user.click(first.querySelector<HTMLElement>('.tx-row .hit')!);
    await waitFor(() => expect(text(pane())).toContain('not every bank is in it'));
  });

  it('opens a large payment pressed in Analysis, pages below its month’s start', async () => {
    const app = await open({ money: { page: 5 } });
    await place(app, 'Analysis');
    const largest = await screen.findByRole('region', { name: 'Largest payments' });
    await app.user.click(within(largest).getAllByRole('button')[0]!);
    await waitFor(() => expect(text(pane())).toContain('₹32,000'));
    await waitFor(() => expect(document.activeElement?.getAttribute('aria-current')).toBe('true'));
  });

  it('opens a dialog where there is no room beside the list', async () => {
    const app = await list({}, 390);
    expect(screen.queryByRole('region', { name: 'Selected payment' })).toBeNull();
    await app.user.click(row(/^Maple Residency/));
    await waitFor(() => expect(text(dialog('Maple Residency'))).toContain('₹32,000.00'));
  });

  it('narrows by search across every month, and shows everything again', async () => {
    const app = await list();
    await search(app, 'headphones');
    await waitFor(() => expect(text(region('Transactions'))).toContain('1 payment'));
    await search(app, 'zzz');
    await waitFor(() => expect(screen.getByText('Nothing matches')).toBeTruthy());
    await app.user.click(screen.getByRole('button', { name: 'Show everything' }));
    await waitFor(() => expect(region('Transactions').querySelector('[data-key]')).toBeTruthy());
  });

  it('goes to search with /', async () => {
    const app = await open();
    await app.user.keyboard('/');
    await waitFor(() =>
      expect(document.activeElement).toBe(
        screen.getByRole('searchbox', { name: 'Search all transactions' }),
      ),
    );
  });

  it('filters by account, category and direction from their chips', async () => {
    const app = await list();
    await app.user.click(screen.getByRole('button', { name: 'In and out' }));
    await app.user.click(within(dialog('In and out')).getByRole('button', { name: 'Money in' }));
    await waitFor(() => expect(text(region('Transactions'))).toContain('1 payment'));
    expect(row(/^Fernlight Labs/)).toBeTruthy();
    await app.user.click(screen.getByRole('button', { name: 'Remove filter Money in' }));
    await app.user.click(screen.getByRole('button', { name: 'Account' }));
    await app.user.click(within(dialog('Account')).getByRole('button', { name: 'Harbour Card' }));
    await waitFor(() =>
      expect(screen.getByRole('button', { name: 'Remove filter Harbour Card' })).toBeTruthy(),
    );
  });

  it('folds a day’s small payments into one row, which unfolds by keyboard', async () => {
    const app = await list();
    const fold = () => screen.getAllByRole('button', { name: /small payments/ })[0]!;
    expect(fold().getAttribute('aria-expanded')).toBe('false');
    expect(text(fold())).toMatch(/\d small payments ₹/);
    expect(
      within(region('Transactions')).queryByRole('button', { name: /^Lakshmi Tea Stall/ }),
    ).toBeNull();
    fold().focus();
    await app.user.keyboard('{Enter}');
    expect(fold().getAttribute('aria-expanded')).toBe('true');
    expect(row(/^Lakshmi Tea Stall/)).toBeTruthy();
  });

  it('asks whether a new category is for every payment or only this one', async () => {
    const app = await list();
    await app.user.click(row(/^Cedar Electronics|^Loom and Thread/));
    const pill = () => within(pane()).getByRole('button', { name: /^Category: Shopping/ });
    await waitFor(() => expect(pill()).toBeTruthy());
    await app.user.click(pill());
    const picker = () => dialog(/^Category for/);
    await app.user.click(within(picker()).getAllByRole('button', { name: 'Eating out' })[0]!);
    expect(within(picker()).getByRole('button', { name: /^All payments to/ })).toBeTruthy();
    await app.user.click(within(picker()).getByRole('button', { name: 'Only this one' }));
    await waitFor(() =>
      expect(within(pane()).getByRole('button', { name: /^Category: Eating out/ })).toBeTruthy(),
    );
    expect(acts(app, 'categorise')[0]).toMatchObject({ category: 'eating_out', payee: false });
    expect(text(pane())).toContain('Chosen for this payment alone.');
    await undo(app);
    await waitFor(() => expect(pill()).toBeTruthy());
  });

  it('makes a category from the picker and files the payment under it', async () => {
    const app = await list();
    await app.user.click(row(/^Cedar Electronics|^Loom and Thread/));
    await waitFor(() =>
      expect(within(pane()).getByRole('button', { name: /^Category: Shopping/ })).toBeTruthy(),
    );
    await app.user.click(within(pane()).getByRole('button', { name: /^Category: Shopping/ }));
    const picker = () => dialog(/^Category for|^New category|^Move to/);
    await app.user.click(within(picker()).getByRole('button', { name: 'New category' }));
    const name = within(picker()).getByRole('textbox', { name: 'New category name' });
    await waitFor(() => expect(document.activeElement).toBe(name));
    await app.user.type(name, 'groceries{Enter}');
    expect(text(picker())).toContain('There is a category of that name.');
    await app.user.clear(name);
    await app.user.type(name, 'Gadgets{Enter}');
    await app.user.click(await within(picker()).findByRole('button', { name: 'Only this one' }));
    await waitFor(() =>
      expect(within(pane()).getByRole('button', { name: /^Category: Gadgets/ })).toBeTruthy(),
    );
    expect(acts(app, 'categorise')[0]!.category).toBe(acts(app, 'category_save')[0]!.id);
  });

  it('opens the category menu with C on a row', async () => {
    const app = await list();
    row(/^Cedar Electronics|^Loom and Thread/).focus();
    await app.user.keyboard('c');
    await waitFor(() => expect(dialog(/^Category for/)).toBeTruthy());
  });

  it('moves several ticked payments at once', async () => {
    const app = await list();
    const boxes = () =>
      within(region('Transactions')).getAllByRole('checkbox', {
        name: /^Select (Corner|Cafe|Citycab)/,
      });
    await app.user.click(boxes()[0]!);
    await app.user.click(boxes()[1]!);
    const bar = screen.getByRole('toolbar', { name: 'Selected payments' });
    expect(text(bar)).toContain('2 selected');
    await app.user.click(within(bar).getByRole('button', { name: 'Category' }));
    await app.user.click(
      within(dialog('Category for 2 payments')).getAllByRole('button', { name: 'Other' })[0]!,
    );
    await waitFor(() => expect(acts(app, 'categorise')).toHaveLength(1));
    expect(acts(app, 'categorise')[0]).toMatchObject({ category: 'other', payee: false });
    expect((acts(app, 'categorise')[0]!.ids as string[]).length).toBe(2);
  });

  it('saves a note, renames a payee and takes back a transfer', async () => {
    const app = await list();
    await app.user.click(row(/^Maple Residency/));
    await waitFor(() => expect(within(pane()).getByRole('textbox', { name: 'Note' })).toBeTruthy());
    await app.user.type(within(pane()).getByRole('textbox', { name: 'Note' }), 'Paid early');
    await app.user.tab();
    await waitFor(() => expect(acts(app, 'note')).toMatchObject([{ text: 'Paid early' }]));
    await settle();
    await app.user.click(within(pane()).getByRole('button', { name: 'Rename payee' }));
    const name = within(pane()).getByRole('textbox', { name: 'Payee name' });
    await app.user.clear(name);
    await app.user.type(name, 'Landlord{Enter}');
    await waitFor(() => expect(row(/^Landlord/)).toBeTruthy());
    await app.user.click(row(/^Card bill/));
    await waitFor(() => expect(text(pane())).toContain('It counts nowhere.'));
    await app.user.click(within(pane()).getByRole('button', { name: 'This was not a transfer' }));
    await waitFor(() => expect(acts(app, 'not_transfer')).toHaveLength(1));
  });

  it('reads further pages on asking', async () => {
    const app = await list({ money: { page: 10 } });
    const count = () => region('Transactions').querySelectorAll('[data-key]').length;
    const first = count();
    await app.user.click(screen.getByRole('button', { name: 'Show more' }));
    await waitFor(() => expect(count()).toBeGreaterThan(first));
  });
});

describe('Every month', () => {
  it('lists what repeats in groups, with one payee beside it', async () => {
    const app = await open();
    await place(app, 'Analysis');
    await waitFor(() => expect(region('What repeats')).toBeTruthy());
    expect(text(region('What repeats'))).toContain('Loans and investments');
    expect(text(region('What repeats'))).toContain('Goes out every month');
    await app.user.click(
      within(region('What repeats')).getByRole('button', { name: /^Northway Loan/ }),
    );
    await waitFor(() => expect(text(region('Selected payee'))).toContain('Northway Loan'));
    expect(
      within(region('What repeats')).getAllByRole('img', { name: /^Seen in \d+ months? of/ })
        .length,
    ).toBeGreaterThan(3);
  });
});

describe('adding files', () => {
  const chooser = () => screen.getByLabelText('Statement files') as HTMLInputElement;
  const file = (name: string, size = 4, holds = name) =>
    new File([holds, new Uint8Array(Math.max(0, size - holds.length))], name);
  // A chooser may be told to show every file.
  const add = (_: App, ...files: File[]) =>
    userEvent.setup({ applyAccept: false }).upload(chooser(), files);

  it('sends each in parts of at most 700,000 characters', async () => {
    const app = await open();
    await add(app, file('Big.pdf', 1_100_000), file('Small.csv'));
    await waitFor(() => expect(acts(app, 'add_file')).toHaveLength(4));
    const parts = acts(app, 'add_file');
    expect(parts.map((p) => [p.name, p.part, p.parts])).toEqual([
      ['Big.pdf', 0, 3],
      ['Big.pdf', 1, 3],
      ['Big.pdf', 2, 3],
      ['Small.csv', 0, 1],
    ]);
    expect(Math.max(...parts.map((p) => (p.data as string).length))).toBeLessThanOrEqual(700_000);
    await waitFor(() => expect(screen.getByText('Reading Big.pdf')).toBeTruthy());
    expect(screen.getByText('1 file left after this one.')).toBeTruthy();
  });

  it('says plainly what it cannot take, until dismissed', async () => {
    const app = await open();
    await add(app, file('First.pdf', 4, 'alike'));
    await waitFor(() => expect(acts(app, 'add_file')).toHaveLength(1));
    await add(
      app,
      file('Photo.png'),
      file('Huge.pdf', 21 * 1024 * 1024),
      file('Again.pdf', 4, 'alike'),
    );
    // Several are one row, with each in its list.
    await waitFor(() => expect(screen.getByText('3 files could not be added')).toBeTruthy());
    await app.user.click(screen.getByRole('button', { name: 'See them' }));
    expect(screen.getByText(/That file was already added, on 26 December/)).toBeTruthy();
    expect(screen.getByText('Not a statement file. Add a PDF, XLS, XLSX or CSV.')).toBeTruthy();
    expect(screen.getByText('Too large. A file can be up to 20 MB.')).toBeTruthy();
    await app.user.click(screen.getByRole('button', { name: 'Dismiss Photo.png' }));
    expect(screen.queryByText(/Not a statement file/)).toBeNull();
    // The next file to dismiss has the keyboard.
    await waitFor(() =>
      expect(document.activeElement?.getAttribute('aria-label')).toMatch(/^Dismiss /),
    );
  });

  it('lists what could not be read, and leaves it out on Dismiss', async () => {
    const app = await open({
      money: { failed: [{ id: 's901', file: 'Scan.pdf', reason: 'This is not a statement.' }] },
    });
    expect(screen.getByText('This is not a statement.')).toBeTruthy();
    await app.user.click(screen.getByRole('button', { name: 'Dismiss Scan.pdf' }));
    await waitFor(() => expect(screen.queryByText('Scan.pdf')).toBeNull());
    expect(acts(app, 'leave_out')).toEqual([{ id: 's901' }]);
  });

  it('counts many failed files in one row, with each in a list', async () => {
    const failed = ['Scan.pdf', 'Photo.pdf', 'Notes.csv'].map((file, i) => ({
      id: `f${i}`,
      file,
      reason: 'This is not a statement.',
    }));
    const app = await open({ money: { failed } });
    expect(screen.getByText('3 files could not be added')).toBeTruthy();
    expect(screen.queryByText('Scan.pdf')).toBeNull();
    await app.user.click(screen.getByRole('button', { name: 'See them' }));
    const panel = () => dialog('Files that could not be added');
    await app.user.click(within(panel()).getByRole('button', { name: 'Dismiss Scan.pdf' }));
    await waitFor(() => expect(within(panel()).queryByText('Scan.pdf')).toBeNull());
    await waitFor(() =>
      expect(document.activeElement?.getAttribute('aria-label')).toBe('Dismiss Photo.pdf'),
    );
    expect(acts(app, 'leave_out')).toEqual([{ id: 'f0' }]);
  });

  it('takes files dropped on the window', async () => {
    const app = await open();
    const dataTransfer = { types: ['Files'], files: [file('Dropped.pdf')] };
    await fireEvent.dragOver(window, { dataTransfer });
    expect(screen.getByText('Drop to add')).toBeTruthy();
    await fireEvent.drop(window, { dataTransfer });
    await waitFor(() => expect(acts(app, 'add_file')).toMatchObject([{ name: 'Dropped.pdf' }]));
    expect(screen.queryByText('Drop to add')).toBeNull();
  });

  it('is what New does on a phone', async () => {
    const app = await open({}, 390);
    await app.user.click(screen.getByRole('button', { name: 'Add statements' }));
    const form = dialog('Add statements');
    expect(within(form).getByRole('button', { name: 'Choose files' })).toBeTruthy();
    await app.user.upload(
      within(form).getByLabelText('Statement files') as HTMLInputElement,
      file('Phone.pdf'),
    );
    await waitFor(() => expect(acts(app, 'add_file')).toHaveLength(1));
    expect(screen.queryByRole('dialog')).toBeNull();
  });
});

describe('a stopped statement', () => {
  const box = (item: Element) =>
    within(item as HTMLElement).getByLabelText('Statement password') as HTMLInputElement;
  async function locked(app: App) {
    await app.user.click(screen.getByRole('button', { name: 'Go through them' }));
    const item = () => dialog('A statement needs a password');
    await waitFor(() => expect(box(item())).toBeTruthy());
    return item;
  }

  it('stays on a wrong password, says so and keeps the box focused', async () => {
    const app = await open();
    const item = await locked(app);
    await app.user.type(box(item()), 'wrong{Enter}');
    await waitFor(() =>
      expect(within(item()).getByRole('button', { name: 'Opening…' })).toBeTruthy(),
    );
    expect(acts(app, 'password')).toMatchObject([{ password: 'wrong', keep: true }]);
    expect(text(item())).toContain('1 of 3');
    app.engine.money.finishReading();
    await waitFor(() => expect(text(item())).toContain('That password did not open it.'), {
      timeout: 3000,
    });
    expect(document.activeElement).toBe(box(item()));
    expect(text(item())).toContain('1 of 3');
  });

  it('goes to the next once it opened, and on until none is left', async () => {
    const app = await open();
    const item = await locked(app);
    await app.user.type(box(item()), 'open sesame');
    await app.user.click(within(item()).getByRole('button', { name: 'Open statement' }));
    await waitFor(() =>
      expect(within(item()).getByRole('button', { name: 'Opening…' })).toBeTruthy(),
    );
    app.engine.money.finishReading();
    const account = () => dialog('A new account: ending 4417');
    await waitFor(() => expect(text(account())).toContain('1 of 2'), { timeout: 3000 });
    await settle();
    await app.user.click(within(account()).getByRole('button', { name: 'Accept account' }));
    const figures = () => dialog('A statement does not add up');
    await waitFor(() =>
      expect(within(figures()).getByRole('button', { name: 'Leave it out' })).toBeTruthy(),
    );
    await settle();
    await app.user.click(within(figures()).getByRole('button', { name: 'Leave it out' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    expect(screen.queryByRole('button', { name: 'Go through them' })).toBeNull();
  });

  it('has the keyboard in the password box once the statement is read', async () => {
    const app = await open({ money: { stops: ['password'] } });
    const release = app.engine.hold('module_query');
    await app.user.click(screen.getByRole('button', { name: /^Enter password/ }));
    const item = () => dialog('A statement needs a password');
    await waitFor(() => expect(item()).toBeTruthy());
    release();
    await waitFor(() =>
      expect(document.activeElement).toBe(within(item()).getByLabelText('Statement password')),
    );
  });

  it('offers only accounts of the kind it is, as the one it already is', async () => {
    const app = await open({ money: { stops: ['account'] } });
    await app.user.click(screen.getByRole('button', { name: /^Look/ }));
    const item = () => dialog('A new account: ending 4417');
    const same = () => within(item()).getByRole('combobox', { name: 'It is this account' });
    await waitFor(() => expect(same()).toBeTruthy());
    const offered = () => [...same().querySelectorAll('option')].map((o) => o.textContent);
    expect(offered()).toEqual([
      'No, it is new',
      'Harbour Card',
      'Harbour Classic',
      'Harbour Gold',
      'Harbour Platinum',
    ]);
    await app.user.selectOptions(within(item()).getByRole('combobox', { name: 'Kind' }), 'loan');
    expect(offered()).toEqual(['No, it is new', 'Northway Loan']);
  });

  it('accepts a new account, renamed', async () => {
    const app = await open({ money: { stops: ['account'] } });
    await app.user.click(screen.getByRole('button', { name: /^Look/ }));
    const item = () => dialog('A new account: ending 4417');
    await waitFor(() => expect(within(item()).getByRole('textbox', { name: 'Name' })).toBeTruthy());
    await app.user.clear(within(item()).getByRole('textbox', { name: 'Name' }));
    await app.user.type(within(item()).getByRole('textbox', { name: 'Name' }), 'Quay');
    await app.user.click(within(item()).getByRole('button', { name: 'Accept account' }));
    await waitFor(() =>
      expect(acts(app, 'accept_account')).toEqual([
        { id: 'st-acct', accounts: [{ id: 'n0', name: 'Quay', kind: 'card', same: null }] },
      ]),
    );
  });

  it('shows the figures that are off, to count anyway or leave out', async () => {
    const app = await open({ money: { stops: ['figures'] } });
    await app.user.click(screen.getByRole('button', { name: /^See figures/ }));
    const item = () => dialog('A statement does not add up');
    await waitFor(() => expect(text(item())).toContain('₹42,180.00'));
    expect(text(item())).toContain('₹1,250.00');
    expect(within(item()).getByRole('button', { name: 'Count it anyway' })).toBeTruthy();
    await app.user.click(within(item()).getByRole('button', { name: 'Leave it out' }));
    await waitFor(() => expect(acts(app, 'leave_out')).toEqual([{ id: 'st-figs' }]));
  });

  it('says in one row what many are, in every place', async () => {
    const app = await open({ money: { held: 20 } });
    for (const name of ['Analysis', 'Transactions', 'Accounts']) {
      await place(app, name);
      const row = screen.getByText('20 statements need you').closest<HTMLElement>('.tx-note')!;
      expect(text(row)).toContain('7 passwords, 7 new accounts, 6 do not add up');
      expect(within(row).getAllByRole('button')).toHaveLength(1);
    }
  });

  it('says what one is, with its own button', async () => {
    await open({ money: { stops: ['password'] } });
    expect(screen.getByText('A statement needs a password')).toBeTruthy();
    expect(screen.getByRole('button', { name: /^Enter password/ })).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Go through them' })).toBeNull();
  });

  it('is opened from Home', async () => {
    const app = await renderApp({ modules: ['money'], money: {} });
    await app.user.click(waitingList().getByRole('button', { name: /^Look/ }));
    await waitFor(() => expect(dialog('A new account: ending 4417')).toBeTruthy());
  });
});

describe('the states', () => {
  it('starts with one thing to do', async () => {
    await open({ money: { empty: true } });
    expect(screen.getByRole('heading', { name: 'No statements yet' })).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Add statement files' })).toBeTruthy();
    expect(screen.queryByRole('region', { name: /^Spent in/ })).toBeNull();
  });

  it('says the reader is being set up, or why it could not be, with Try again', async () => {
    const app = await open({
      money: { reader: { state: 'failed', reason: 'uv is not installed.' } },
    });
    expect(screen.getByText('uv is not installed.')).toBeTruthy();
    await app.user.click(screen.getByRole('button', { name: 'Try again' }));
    await waitFor(() => expect(screen.getByText('Setting up the statement reader')).toBeTruthy());
  });

  it('keeps what was seen readable on a phone when the Mac is away, with changes off', async () => {
    const app = await open(
      {
        device: { platform: 'android', name: 'Phone', role: 'companion', engineName: 'Sam’s Mac' },
      },
      390,
    );
    await place(app, 'Transactions');
    await waitFor(() => expect(region('Transactions').querySelector('[data-key]')).toBeTruthy());
    await app.user.click(
      within(region('Transactions')).getAllByRole('button', { name: /^Maple Residency/ })[0]!,
    );
    const item = () => dialog('Maple Residency');
    await waitFor(() =>
      expect(within(item()).getByRole('button', { name: /^Category:/ })).toBeTruthy(),
    );
    app.engine.stop();
    await waitFor(() =>
      expect(
        (within(item()).getByRole('button', { name: /^Category:/ }) as HTMLButtonElement).disabled,
      ).toBe(true),
    );
    expect(text(item())).toContain('₹32,000.00');
  });
});

describe('settings', () => {
  async function settings(part: RegExp) {
    const app = await open();
    await app.user.click(screen.getByRole('button', { name: 'Statements and categories' }));
    const panel = () => dialog('Settings');
    await waitFor(() => expect(within(panel()).getByRole('button', { name: part })).toBeTruthy());
    await app.user.click(within(panel()).getByRole('button', { name: part }));
    return { app, panel };
  }

  it('renames a category, stops it counting and removes it, asking where its payees go', async () => {
    const { app, panel } = await settings(/^Categories/);
    const name = () => within(panel()).getByRole('textbox', { name: 'Name' });
    const edit = () => within(panel()).getByRole('button', { name: 'Edit Groceries' });
    await waitFor(() => expect(edit()).toBeTruthy());
    await app.user.click(within(panel()).getByRole('switch', { name: 'Count Groceries as spent' }));
    await waitFor(() =>
      expect(acts(app, 'category_save')).toMatchObject([{ id: 'groceries', counts: false }]),
    );
    await app.user.click(edit());
    expect((name() as HTMLInputElement).value).toBe('Groceries');
    await app.user.click(within(panel()).getByRole('button', { name: 'Teal' }));
    await app.user.click(within(panel()).getByRole('button', { name: 'Remove category' }));
    const remove = () => dialog('Remove Groceries');
    await app.user.click(within(remove()).getByRole('button', { name: /^Move them to/ }));
    await app.user.click(within(remove()).getByRole('button', { name: 'Eating out' }));
    await app.user.click(within(remove()).getByRole('button', { name: 'Remove Groceries' }));
    await waitFor(() =>
      expect(acts(app, 'category_remove')).toEqual([{ id: 'groceries', to: 'eating_out' }]),
    );
    // The button pressed has gone: the next category has the keyboard.
    await waitFor(() =>
      expect(document.activeElement?.getAttribute('aria-label')).toBe('Edit Eating out'),
    );
  });

  it('adds, renames, recolours, moves and removes a subcategory', async () => {
    const { app, panel } = await settings(/^Categories/);
    const fold = () => within(panel()).getByRole('button', { name: 'Subcategories of Shopping' });
    await waitFor(() => expect(fold()).toBeTruthy());
    await app.user.click(fold());
    await app.user.type(
      within(panel()).getByRole('textbox', { name: 'New subcategory of Shopping' }),
      'Books{Enter}',
    );
    const books = () => within(panel()).getByRole('textbox', { name: 'Name of Books' });
    await waitFor(() => expect(books()).toBeTruthy());
    expect(acts(app, 'category_save')).toMatchObject([
      { name: 'Books', parent: 'shopping', colour: 'pink' },
    ]);
    await app.user.clear(books());
    await app.user.type(books(), 'Reading{Enter}');
    const dots = () => within(panel()).getByRole('button', { name: 'Move or remove Reading' });
    await waitFor(() => expect(dots()).toBeTruthy());
    const move = () => dialog('Move Reading');
    await app.user.click(dots());
    await app.user.click(within(move()).getByRole('button', { name: 'Colour and icon' }));
    await app.user.click(within(move()).getByRole('button', { name: 'Teal' }));
    await waitFor(() =>
      expect(acts(app, 'category_save').at(-1)).toMatchObject({ colour: 'teal' }),
    );
    await app.user.click(within(move()).getByRole('button', { name: 'Done' }));
    await app.user.click(within(move()).getByRole('button', { name: 'Into Family' }));
    await waitFor(() =>
      expect(acts(app, 'category_save').at(-1)).toMatchObject({
        parent: 'family',
        colour: 'orange',
      }),
    );
    // Where it now stands is open, with the keyboard on it.
    await waitFor(() => expect(document.activeElement).toBe(dots()));
    await app.user.click(dots());
    await app.user.click(
      within(move()).getByRole('button', { name: 'Make it a category of its own' }),
    );
    await waitFor(() => expect(acts(app, 'category_save').at(-1)).toMatchObject({ parent: null }));
    await waitFor(() =>
      expect(document.activeElement).toBe(
        within(panel()).getByRole('button', { name: 'Edit Reading' }),
      ),
    );
  });

  it('adds a category, and refuses a name that is taken', async () => {
    const { app, panel } = await settings(/^Categories/);
    const field = () => within(panel()).getByRole('textbox', { name: 'New category name' });
    await waitFor(() => expect(field()).toBeTruthy());
    await app.user.type(field(), 'family{Enter}');
    expect(text(panel())).toContain('There is a category of that name.');
    await app.user.clear(field());
    await app.user.type(field(), 'Pets{Enter}');
    await waitFor(() =>
      expect(within(panel()).getByRole('button', { name: 'Edit Pets' })).toBeTruthy(),
    );
  });

  it('removes a statement once confirmed', async () => {
    const { app, panel } = await settings(/^Statements/);
    const remove = () =>
      within(panel()).getByRole('button', { name: 'Remove Harbour-Bank-Nov-2026.pdf' });
    await waitFor(() => expect(remove()).toBeTruthy());
    await app.user.click(remove());
    await app.user.click(
      within(dialog('Remove this statement?')).getByRole('button', { name: 'Remove' }),
    );
    await waitFor(() => expect(acts(app, 'statement_remove')).toEqual([{ id: 's-bank-2026-11' }]));
    await waitFor(() =>
      expect(document.activeElement?.getAttribute('aria-label')).toMatch(
        /^Remove .*\.(pdf|csv|xlsx)$/,
      ),
    );
  });

  it('saves and removes passwords, and renames an account', async () => {
    const { app, panel } = await settings(/^Saved passwords/);
    await waitFor(() => expect(within(panel()).getByLabelText('What to call it')).toBeTruthy());
    await app.user.type(within(panel()).getByLabelText('What to call it'), 'Quay');
    await app.user.type(within(panel()).getByLabelText('Password'), 'secret{Enter}');
    await waitFor(() =>
      expect(within(panel()).getByRole('button', { name: 'Remove password Quay' })).toBeTruthy(),
    );
    expect(text(panel())).not.toContain('secret');
    await app.user.click(within(panel()).getByRole('button', { name: 'Remove password Quay' }));
    await waitFor(() =>
      expect(document.activeElement?.getAttribute('aria-label')).toMatch(
        /^Remove password|What to call it/,
      ),
    );
  });
});

describe('the command menu', () => {
  it('offers adding statements and what waits', async () => {
    const app = await open();
    await app.user.keyboard('{Meta>}k{/Meta}');
    await app.user.type(screen.getByRole('combobox'), 'statement');
    const options = within(dialog('Command menu'))
      .getAllByRole('option')
      .map((o) => o.textContent);
    expect(options.join()).toContain('Add statements');
    expect(options.join()).toContain('A statement needs a password');
  });
});

describe('selecting by touch', () => {
  const rows = () => region('Transactions');
  async function phone() {
    const app = await open({ device: { platform: 'android' } }, 390);
    await place(app, 'Transactions');
    await waitFor(() => expect(rows().querySelector('[data-key]')).toBeTruthy());
    return app;
  }

  it('has no box on a row until Select, then ticks by pressing rows, until Done', async () => {
    const app = await phone();
    expect(within(rows()).queryAllByRole('checkbox')).toHaveLength(0);
    await app.user.click(within(rows()).getByRole('button', { name: 'Select' }));
    const bar = () => screen.getByRole('toolbar', { name: 'Selected payments' });
    expect(text(bar())).toContain('0 selected');
    await app.user.click(within(rows()).getAllByRole('button', { name: /^Maple Residency/ })[0]!);
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(text(bar())).toContain('1 selected');
    expect(text(bar())).toContain('₹32,000 out');
    await app.user.click(within(bar()).getByRole('button', { name: 'Done' }));
    expect(within(rows()).queryAllByRole('checkbox')).toHaveLength(0);
    await app.user.click(within(rows()).getAllByRole('button', { name: /^Maple Residency/ })[0]!);
    await waitFor(() => expect(dialog('Maple Residency')).toBeTruthy());
  });

  it('says in words the category a face already shows, and keeps a person’s chip', async () => {
    await phone();
    const row = (name: RegExp) =>
      within(rows()).getAllByRole('button', { name })[0]!.closest('.tx-row')!;
    expect(row(/^Maple Residency/).classList.contains('same')).toBe(true);
    expect(text(row(/^Maple Residency/))).toContain('Home and bills · Harbour Bank');
    expect(row(/^Neel Banerjee|^Pranav Kulkarni/).classList.contains('same')).toBe(false);
  });
});

describe('the command menu goes to places', () => {
  async function run(app: App, words: string, label: RegExp) {
    await app.user.keyboard('{Meta>}k{/Meta}');
    await app.user.type(screen.getByRole('combobox'), words);
    // A marked letter is an element of its own, so the words are read from the text.
    const options = within(dialog('Command menu')).getAllByRole('option');
    await app.user.click(
      options.find((o) => label.test(o.querySelector('.txt span')!.textContent!))!,
    );
  }

  it('opens Every month, Accounts and the cards of names from anywhere', async () => {
    const app = await renderApp({ modules: ['money'], money: {} });
    await run(app, 'every month', /^Every month/);
    await waitFor(() => expect(region('What repeats')).toBeTruthy());
    await run(app, 'accounts', /^Accounts/);
    await waitFor(() =>
      expect(screen.getByRole('radio', { name: 'Accounts' }).getAttribute('aria-checked')).toBe(
        'true',
      ),
    );
    await run(app, 'sort pay', /^Sort payees/);
    await waitFor(() => expect(dialog('Sort payees')).toBeTruthy());
  });
});

describe('what a real browser showed of the list', () => {
  const css = ['money', 'money-list']
    .map((f) => readFileSync(`src/lib/design/${f}.css`, 'utf8'))
    .join('')
    .replace(/\/\*[\s\S]*?\*\//g, '');
  const rule = (on: string) =>
    [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)]
      .filter((m) => m[1]!.split(',').some((s) => s.trim() === on))
      .map((m) => m[2]!)
      .join('');

  it('cuts the rows’ placed words with the list, so that the page never scrolls', () => {
    expect(rule('.tx-split.listed .lscroll')).toMatch(/position: relative/);
    expect(rule('.tx-split.listed .lscroll')).toMatch(/overflow-anchor: none/);
  });

  it('keeps search and chips in one row beside the panel, so that no row moves down', () => {
    expect(rule('body:not(.is-phone) .tx-listpane .ltop')).toMatch(/flex-wrap: wrap/);
    expect(rule('body:not(.is-phone) .tx-listpane .tx-search')).toMatch(/flex: 1 1 1\d\dpx/);
  });

  it('lets the month bar stick: the split is not the phone’s card, which cuts what it holds', async () => {
    await phoneList();
    expect(document.querySelector('.tx-split')!.classList.contains('list')).toBe(false);
    expect(rule('.tx-split.listed:not(.own) .tx-monthbar')).toMatch(/position: sticky/);
    expect(rule('.tx-split.listed:not(.own) .tx-monthbar')).toMatch(/top: var\(--under/);
    expect(rule('.tx-split:not(.wide) .tx-selbar')).toMatch(/position: sticky/);
  });

  it('puts a month jumped to right under the bars that stay, on a phone', async () => {
    // A day 500px down the page, under a top bar of 56 and a month bar of 80.
    vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockImplementation(function (
      this: HTMLElement,
    ) {
      return this.matches('.topbar') ? 56 : this.matches('.tx-monthbar') ? 80 : 0;
    });
    const app = await phoneList(390, { money: { page: 20 } });
    vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(function (
      this: HTMLElement,
    ) {
      return { top: this.dataset.day ? 500 : 0, bottom: 0 } as DOMRect;
    });
    const page = document.getElementById('scroll')!;
    const moved = vi.spyOn(page, 'scrollTop', 'set');
    await app.user.click(screen.getByRole('button', { name: 'Older month' }));
    await waitFor(() => expect(moved).toHaveBeenLastCalledWith(364));
    vi.restoreAllMocks();
  });

  it('stands the month under the phone’s own bar', async () => {
    vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockImplementation(function (
      this: HTMLElement,
    ) {
      return this.matches('.topbar') ? 80 : 0;
    });
    await phoneList();
    expect(
      document.querySelector<HTMLElement>('.tx-listpane')!.style.getPropertyValue('--under'),
    ).toBe('80px');
    vi.restoreAllMocks();
  });

  it('gives the figures of a phone their own line, where Select is not cut off', () => {
    expect(rule('.tx-monthsum')).toMatch(/flex-wrap: wrap/);
    expect(rule('body.is-phone .tx-monthsum')).toMatch(/flex: 1 1 100%/);
    expect(rule('body.is-phone .tx-monthsum')).toMatch(/min-width: 0/);
  });

  it('keeps placed words inside the page, so that a jump never moves the whole app', () => {
    expect(rule('.tx')).toMatch(/position: relative/);
  });

  it('puts the pencil after the last word of a name in the panel', () => {
    expect(rule('.tx-dtop .tx-name h3')).toMatch(/display: inline/);
    expect(rule('.tx-dtop .tx-name .ibtn')).toMatch(/display: inline-grid/);
  });
});

describe('the Every month card', () => {
  it('says how many were seen', async () => {
    await open();
    expect(text(region('Every month'))).toMatch(/\d of \d seen in November/);
  });
});

describe('the keyboard after a button goes', () => {
  async function list() {
    const app = await open();
    await place(app, 'Transactions');
    await waitFor(() => expect(region('Transactions').querySelector('[data-key]')).toBeTruthy());
    return app;
  }

  it('has the category after "This was not a transfer"', async () => {
    const app = await list();
    await app.user.click(
      within(region('Transactions')).getAllByRole('button', { name: /^Card bill/ })[0]!,
    );
    const pane = () => region('Selected payment');
    await app.user.click(
      await within(pane()).findByRole('button', { name: 'This was not a transfer' }),
    );
    await waitFor(() =>
      expect(document.activeElement?.getAttribute('aria-label')).toMatch(/^Category: /),
    );
  });

  it('is in search after "Show everything"', async () => {
    const app = await list();
    const box = screen.getByRole('searchbox', { name: 'Search all transactions' });
    await app.user.type(box, 'zzz');
    await app.user.click(await screen.findByRole('button', { name: 'Show everything' }));
    await waitFor(() => expect(document.activeElement).toBe(box));
  });
});

const android = { platform: 'android' as const };
const rowsList = () => region('Transactions');
async function phoneList(width = 390, options: FakeOptions = {}) {
  const app = await open({ device: android, ...options }, width);
  await place(app, 'Transactions');
  await waitFor(() => expect(rowsList().querySelector('[data-key]')).toBeTruthy());
  return app;
}
const back = async () => {
  window.talaria?.handleBack();
  await new Promise((r) => setTimeout(r, 0));
};
const first = (name: RegExp) => within(rowsList()).getAllByRole('button', { name })[0]!;

describe('removing a category on a phone', () => {
  it('goes back one level at a time, and offers no question mark', async () => {
    const app = await open({ device: android }, 390);
    await app.user.click(screen.getByRole('button', { name: 'Statements and categories' }));
    const panel = () => dialog('Settings');
    await app.user.click(
      await waitFor(() => within(panel()).getByRole('button', { name: /^Categories/ })),
    );
    await app.user.click(
      await waitFor(() => within(panel()).getByRole('button', { name: 'Edit Shopping' })),
    );
    expect(within(panel()).queryByRole('button', { name: 'Question icon' })).toBeNull();
    await app.user.click(within(panel()).getByRole('button', { name: 'Remove category' }));
    const sheet = () => dialog('Remove Shopping');
    await app.user.click(within(sheet()).getByRole('button', { name: /^Move them to/ }));
    await back();
    await waitFor(() =>
      expect(within(sheet()).getByRole('button', { name: 'Remove Shopping' })).toBeTruthy(),
    );
    await back();
    await waitFor(() =>
      expect(screen.queryByRole('dialog', { name: 'Remove Shopping' })).toBeNull(),
    );
    expect(panel()).toBeTruthy();
  });
});

describe('a note saved after its sheet has gone', () => {
  it('still reaches Transactions, with no complaint', async () => {
    const app = await phoneList();
    await app.user.click(first(/^Maple Residency/));
    const note = await within(dialog('Maple Residency')).findByRole('textbox', { name: 'Note' });
    await app.user.type(note, 'Paid early');
    await back();
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    await fireEvent.blur(note);
    await waitFor(() => expect(acts(app, 'note')).toMatchObject([{ text: 'Paid early' }]));
    expect(screen.queryByText(/no module/)).toBeNull();
  });
});

describe('a phone on its side', () => {
  it('has no boxes until Select, whatever its width', async () => {
    const app = await phoneList(844);
    expect(within(rowsList()).queryAllByRole('checkbox')).toHaveLength(0);
    expect(screen.queryByRole('toolbar')).toBeNull();
    await app.user.click(first(/^Maple Residency/));
    // Without layout here there is room beside the list, so it shows there.
    await waitFor(() => expect(text(region('Selected payment'))).toContain('Maple Residency'));
    expect(screen.queryByRole('toolbar')).toBeNull();
  });

  it('leaves selecting once a category is given', async () => {
    const app = await phoneList(844);
    await app.user.click(within(rowsList()).getByRole('button', { name: 'Select' }));
    await app.user.click(first(/^Maple Residency/));
    await app.user.click(
      within(screen.getByRole('toolbar')).getByRole('button', { name: 'Category' }),
    );
    await app.user.click(within(dialog(/^Category for/)).getByRole('button', { name: 'Other' }));
    await waitFor(() => expect(screen.queryByRole('toolbar')).toBeNull());
    expect(within(rowsList()).queryAllByRole('checkbox')).toHaveLength(0);
  });
});

describe('Back', () => {
  it('returns to Analysis from a category pressed there, after leaving selecting', async () => {
    const app = await open({ device: android }, 390);
    await pressGroceries(app);
    await waitFor(() => expect(rowsList().querySelector('[data-key]')).toBeTruthy());
    await app.user.click(within(rowsList()).getByRole('button', { name: 'Select' }));
    await back();
    await waitFor(() => expect(within(rowsList()).queryAllByRole('checkbox')).toHaveLength(0));
    await back();
    await waitFor(() => expect(region('Categories')).toBeTruthy());
  });

  it('goes Home once the user has chosen a place themselves', async () => {
    const app = await open({ device: android }, 390);
    await pressGroceries(app);
    await place(app, 'Analysis');
    await back();
    await waitFor(() =>
      expect(screen.queryByRole('radiogroup', { name: 'Transactions' })).toBeNull(),
    );
  });

  it('returns to a payee from a payment opened inside it', async () => {
    const app = await open({ device: android }, 390);
    await place(app, 'Analysis');
    const repeats = await screen.findByRole('region', { name: 'What repeats' });
    await app.user.click(await within(repeats).findByRole('button', { name: /^Northway Loan/ }));
    const payee = () => dialog('Northway Loan');
    await waitFor(() =>
      expect(within(payee()).getByRole('region', { name: 'Payments' })).toBeTruthy(),
    );
    await app.user.click(
      within(within(payee()).getByRole('region', { name: 'Payments' })).getAllByRole('button')[0]!,
    );
    await waitFor(() =>
      expect(within(dialog('Northway Loan')).getByRole('textbox', { name: 'Note' })).toBeTruthy(),
    );
    await back();
    await waitFor(() =>
      expect(within(payee()).getByRole('region', { name: 'Payments' })).toBeTruthy(),
    );
    await back();
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    expect(region('What repeats')).toBeTruthy();
  });
});

describe('on a phone', () => {
  it('asks the keyboard for Go on the password', async () => {
    const app = await open({ device: android, money: { stops: ['password'] } }, 390);
    await app.user.click(screen.getByRole('button', { name: /^Enter password/ }));
    const box = await within(dialog('A statement needs a password')).findByLabelText(
      'Statement password',
    );
    expect(box.getAttribute('enterkeyhint')).toBe('go');
    expect(box.closest('form')!.querySelector('[type="submit"]')).toBeTruthy();
  });

  it('chooses a kind from a sheet, not the system’s list', async () => {
    const app = await open({ device: android, money: { stops: ['account'] } }, 390);
    await app.user.click(screen.getByRole('button', { name: /^Look/ }));
    const item = () => dialog('A new account: ending 4417');
    await app.user.click(await within(item()).findByRole('button', { name: 'Kind: Card' }));
    expect(within(item()).queryByRole('combobox')).toBeNull();
    await app.user.click(within(dialog('Kind')).getByRole('button', { name: 'Loan' }));
    await waitFor(() =>
      expect(within(item()).getByRole('button', { name: 'Kind: Loan' })).toBeTruthy(),
    );
  });

  it('shows a category’s list from the top', async () => {
    const app = await open({ device: android }, 390);
    const page = document.getElementById('scroll')!;
    page.scrollTop = 600;
    await pressGroceries(app);
    await waitFor(() => expect(rowsList().querySelector('[data-key]')).toBeTruthy());
    expect(page.scrollTop).toBe(0);
  });

  it('reads the next page as the end comes near', async () => {
    const seen: ((entries: { isIntersecting: boolean }[]) => void)[] = [];
    vi.stubGlobal(
      'IntersectionObserver',
      class {
        constructor(run: (typeof seen)[number]) {
          seen.push(run);
        }
        observe() {}
        disconnect() {}
      },
    );
    await phoneList(390, { money: { page: 10 } });
    const count = () => rowsList().querySelectorAll('[data-key]').length;
    const before = count();
    seen.at(-1)!([{ isIntersecting: true }]);
    await waitFor(() => expect(count()).toBeGreaterThan(before));
    vi.unstubAllGlobals();
  });

  it('shows on Home what was spent against usual, with a bar of its categories', async () => {
    await renderApp({ modules: ['money'], money: {}, device: android }, 390);
    const card = screen.getByRole('button', { name: /^Transactions:/ });
    expect(card.querySelectorAll('.minibar i').length).toBeGreaterThan(1);
    expect(card.textContent).toMatch(/usual/);
  });
});

describe('what was typed while the Mac was away', () => {
  const companion = {
    platform: 'android' as const,
    name: 'Phone',
    role: 'companion' as const,
    engineName: 'Sam’s Mac',
  };
  async function away() {
    const app = await phoneList(390, { device: companion });
    await app.user.click(first(/^Maple Residency/));
    const item = () => dialog('Maple Residency');
    await within(item()).findByRole('textbox', { name: 'Note' });
    return { app, item };
  }
  const note = (item: () => HTMLElement) =>
    within(item()).getByRole('textbox', { name: 'Note' }) as HTMLTextAreaElement;
  async function returns(app: App) {
    app.engine.recover();
    app.engine.changed();
    await waitFor(() => expect(screen.queryByText(/Your Mac is not answering/)).toBeNull());
  }
  async function reopen(app: App) {
    await back();
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    await app.user.click(first(/^Maple Residency/));
  }
  /** The note is typed, and the Mac goes before it is left. */
  async function typedAway() {
    const { app, item } = await away();
    await app.user.type(note(item), 'Paid early');
    app.engine.drop();
    await app.user.tab();
    await waitFor(() => expect(within(item()).getByText('Not saved')).toBeTruthy());
    return { app, item };
  }

  it('is marked "Not saved" with Save, also when opened again', async () => {
    const { app, item } = await typedAway();
    await reopen(app);
    await waitFor(() => expect(note(item).value).toBe('Paid early'));
    expect(within(item()).getByText('Not saved')).toBeTruthy();
    await returns(app);
    const save = () =>
      within(item()).getByRole('button', { name: 'Save note' }) as HTMLButtonElement;
    await waitFor(() => expect(save().disabled).toBe(false));
    await app.user.click(save());
    await waitFor(() => expect(within(item()).queryByText('Not saved')).toBeNull());
    expect(acts(app, 'note').at(-1)).toMatchObject({ text: 'Paid early' });
  });

  it('never replaces a newer note without saying what is there', async () => {
    const { app, item } = await typedAway();
    await returns(app);
    // Another device writes one meanwhile.
    const row = app.engine.money.query('transactions', { month: '2026-11', search: 'Maple' }) as {
      days: { rows: { id: string }[] }[];
    };
    app.engine.money.act('note', { id: row.days[0]!.rows[0]!.id, text: 'Paid by cheque' });
    app.engine.changed();
    await waitFor(() => expect(text(item())).toContain('It now says “Paid by cheque”.'));
    const sent = acts(app, 'note').length;
    await app.user.click(note(item));
    await app.user.tab();
    expect(acts(app, 'note')).toHaveLength(sent);
    await app.user.click(within(item()).getByRole('button', { name: 'Discard' }));
    await waitFor(() => expect(note(item).value).toBe('Paid by cheque'));
  });

  it('keeps a payee’s new name the same way', async () => {
    const { app, item } = await away();
    await app.user.click(within(item()).getByRole('button', { name: 'Rename payee' }));
    const field = within(item()).getByRole('textbox', { name: 'Payee name' });
    await app.user.clear(field);
    await app.user.type(field, 'Landlord');
    app.engine.drop();
    await app.user.keyboard('{Enter}');
    await waitFor(() => expect(text(item())).toContain('Not saved: “Landlord”'));
    await returns(app);
    await app.user.click(within(item()).getByRole('button', { name: 'Save name' }));
    await waitFor(() => expect(within(dialog('Landlord')).queryByText(/Not saved/)).toBeNull());
  });
});

describe('coming back to Analysis', () => {
  it('is where it was scrolled to', async () => {
    const app = await open({ device: android }, 390);
    const page = document.getElementById('scroll')!;
    page.scrollTop = 600;
    await pressGroceries(app);
    await waitFor(() => expect(rowsList().querySelector('[data-key]')).toBeTruthy());
    expect(page.scrollTop).toBe(0);
    await back();
    await waitFor(() => expect(region('Categories')).toBeTruthy());
    await waitFor(() => expect(page.scrollTop).toBe(600));
  });
});

describe('Home’s small cards', () => {
  it('say a sentence only where a coloured bar goes with it', async () => {
    await renderApp({ modules: ['money', 'resume'], money: {}, device: android }, 390);
    const card = screen.getByRole('button', { name: /^Resume:/ });
    expect(card.querySelector('.minidetail')).toBeNull();
  });
});

describe('very large system text', () => {
  it('is flagged for the layout, from what the shell measures', async () => {
    const height = Object.getOwnPropertyDescriptor(HTMLElement.prototype, 'offsetHeight');
    Object.defineProperty(HTMLElement.prototype, 'offsetHeight', {
      configurable: true,
      get() {
        return this.style.fontSize === '100px' ? 200 : 0;
      },
    });
    await open();
    expect(document.documentElement.hasAttribute('data-large')).toBe(true);
    Object.defineProperty(HTMLElement.prototype, 'offsetHeight', height!);
  });
});

describe('opened from Home and from Activity', () => {
  const start = (more: FakeOptions = {}) => renderApp({ modules: ['money'], money: {}, ...more });
  const entry = (title: string, id: string) => ({
    title,
    detail: 'Sorted',
    module: 'money',
    item: { module: 'money', id },
  });
  const history = () => screen.getByRole('region', { name: /activity/i });

  it.each([
    [/^Enter password/, 'A statement needs a password', 'Statement password'],
    [/^Look/, 'A new account: ending 4417', 'Name'],
    [/^See figures/, 'A statement does not add up', null],
  ] as const)('opens what waits (%s), with what it says', async (button, title, field) => {
    const app = await start();
    await app.user.click(waitingList().getByRole('button', { name: button }));
    await waitFor(() => expect(dialog(title)).toBeTruthy());
    if (field)
      await waitFor(() => expect(within(dialog(title)).getByLabelText(field)).toBeTruthy());
    else await waitFor(() => expect(text(dialog(title))).toContain('₹42,180.00'));
  });

  it('steps on through what waits', async () => {
    const app = await start();
    await app.user.click(waitingList().getByRole('button', { name: /^Enter password/ }));
    for (const title of ['A new account: ending 4417', 'A statement does not add up']) {
      await app.user.click(screen.getByRole('button', { name: 'Next item' }));
      await waitFor(() =>
        expect(within(dialog(title)).getByRole('button', { name: 'Leave it out' })).toBeTruthy(),
      );
    }
  });

  it('opens a payee and a payment from Activity', async () => {
    const app = await start({ activity: [entry('Payee sorted', 'payee:prent')] });
    await app.user.click(within(history()).getByRole('button', { name: /Payee sorted/ }));
    await waitFor(() =>
      expect(
        within(dialog('Maple Residency')).getByRole('region', { name: 'Month by month' }),
      ).toBeTruthy(),
    );
    const rows = app.engine.money.query('transactions', { month: '2026-11', search: 'Maple' }) as {
      days: { rows: { id: string }[] }[];
    };
    cleanup();
    const other = await renderApp({
      modules: ['money'],
      money: {},
      activity: [entry('Note saved', rows.days[0]!.rows[0]!.id)],
    });
    await other.user.click(within(history()).getByRole('button', { name: /Note saved/ }));
    await waitFor(() =>
      expect(within(dialog('Maple Residency')).getByRole('textbox', { name: 'Note' })).toBeTruthy(),
    );
  });

  it.each(['t99999', 'payee:nobody', 'stop:s999'])(
    'says plainly that %s is not there any more',
    async (id) => {
      const app = await start({ activity: [entry('Something', id)] });
      await app.user.click(within(history()).getByRole('button', { name: /Something/ }));
      await waitFor(() =>
        expect(text(screen.getByRole('dialog'))).toContain('That is no longer there.'),
      );
      expect(text(screen.getByRole('dialog'))).not.toContain('Reading');
      await settle();
      await app.user.click(
        within(screen.getByRole('dialog')).getByRole('button', { name: 'Done' }),
      );
      await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    },
  );
});

describe('a password entered in a statement opened from Home', () => {
  const locked = () => dialog('A statement needs a password');
  async function typed(options: FakeOptions) {
    const app = await renderApp({ modules: ['mail', 'money'], ...options });
    await app.user.click(waitingList().getByRole('button', { name: /^Enter password/ }));
    const box = await within(locked()).findByLabelText('Statement password');
    const of = () =>
      text(locked())
        .match(/(\d+) of (\d+)/)!
        .slice(1)
        .map(Number);
    const before = of();
    await app.user.type(box, 'open sesame{Enter}');
    await waitFor(() =>
      expect(within(locked()).getByRole('button', { name: 'Opening…' })).toBeTruthy(),
    );
    app.engine.money.finishReading();
    return { app, before };
  }

  it('keeps the other modules’ items to step through', async () => {
    const { before } = await typed({ money: {} });
    await waitFor(() => expect(dialog('A new account: ending 4417')).toBeTruthy(), {
      timeout: 3000,
    });
    const [, all] = text(screen.getByRole('dialog'))
      .match(/(\d+) of (\d+)/)!
      .slice(1)
      .map(Number);
    expect(all).toBe(before[1]! - 1);
  });

  it('goes on to another module’s item where no statement is left', async () => {
    const { before } = await typed({ money: { stops: ['password'] } });
    await waitFor(
      () => expect(text(screen.getByRole('dialog'))).toContain(`of ${before[1]! - 1}`),
      { timeout: 3000 },
    );
    expect(screen.queryByRole('dialog', { name: 'A statement needs a password' })).toBeNull();
  });
});

describe('someone who only pays the user', () => {
  it('can have all of it shown', async () => {
    const app = await open();
    await place(app, 'Transactions');
    await app.user.click((await screen.findAllByRole('button', { name: /^Fernlight Labs/ }))[0]!);
    const pane = () => region('Selected payment');
    await app.user.click(
      await within(pane()).findByRole('button', { name: /^Show all \d+ transactions/ }),
    );
    await waitFor(() =>
      expect(screen.getByRole('button', { name: 'Remove filter Fernlight Labs' })).toBeTruthy(),
    );
  });
});

describe('the two greys', () => {
  it('are told apart: Not sorted is the lighter one', async () => {
    await open();
    const dot = (name: RegExp) =>
      within(region('Categories')).getByRole('button', { name }).getAttribute('style');
    await waitFor(() => expect(dot(/^Not sorted/)).toContain('var(--cat-unsorted)'));
  });
});

describe('going through what waits while the engine settles it', () => {
  const box = () => screen.getByRole('dialog');
  const count = () => Number(text(box()).match(/\d+ of (\d+)/)?.[1] ?? 1);
  const accept = () => within(box()).getByRole('button', { name: 'Accept account' });
  const only = (more: FakeOptions['money']) => ({
    stops: ['account' as const, 'figures' as const],
    ...more,
  });
  async function through(money: FakeOptions['money'], start: RegExp | string = 'Go through them') {
    const app = await open({ money });
    await app.user.click(screen.getByRole('button', { name: start }));
    await waitFor(() => expect(accept()).toBeTruthy());
    return app;
  }
  const gone = () => expect(text(document.body)).not.toContain('That is no longer there.');

  it('passes over the statements settled with the one accepted', async () => {
    // Twelve wait: accounts and figures, the accounts all for one.
    const app = await through(only({ held: 12 }));
    const all = count();
    await app.user.click(accept());
    await waitFor(() =>
      expect(within(box()).getByRole('button', { name: 'Count it anyway' })).toBeTruthy(),
    );
    await waitFor(() => expect(count()).toBeLessThan(all - 1));
    gone();
  });

  it('moves off one that turns out settled after the step', async () => {
    const app = await through({ stops: ['account'], held: 3, slow: true });
    app.engine.money.waits('s950', 'figures');
    await app.user.click(accept());
    // The next is another for the same account, settled only now.
    await waitFor(() => expect(accept()).toBeTruthy());
    await settle();
    app.engine.money.settle();
    await waitFor(
      () => expect(within(box()).getByRole('button', { name: 'Count it anyway' })).toBeTruthy(),
      { timeout: 3000 },
    );
    gone();
  });

  it('keeps on with what has begun to wait since, and says when all are in', async () => {
    const app = await through({ stops: ['account'] }, /^Look/);
    app.engine.money.waits('s950', 'figures');
    await waitFor(() => expect(count()).toBe(2));
    await app.user.click(accept());
    await waitFor(() =>
      expect(within(box()).getByRole('button', { name: 'Count it anyway' })).toBeTruthy(),
    );
    app.engine.money.waits('s951', 'figures');
    await waitFor(() => expect(count()).toBe(2));
    for (let n = 0; n < 2; n++) {
      await settle();
      await app.user.click(within(box()).getByRole('button', { name: 'Count it anyway' }));
    }
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    await waitFor(() => expect(text(document.body)).toContain('All statements are in.'));
    gone();
  });

  it('does the same from Home, with other modules’ items among them', async () => {
    const app = await renderApp({ modules: ['mail', 'money'], money: only({ held: 8 }) });
    await app.user.click(waitingList().getAllByRole('button', { name: /^Look/ })[0]!);
    await waitFor(() => expect(accept()).toBeTruthy());
    const all = count();
    await app.user.click(accept());
    await waitFor(() => expect(count()).toBeLessThan(all - 1));
    gone();
  });

  it('says that the account is being added', async () => {
    const app = await through({ stops: ['account'] }, /^Look/);
    const release = app.engine.hold('module_act');
    await app.user.click(accept());
    await waitFor(() =>
      expect(within(box()).getByRole('button', { name: 'Adding…' })).toBeTruthy(),
    );
    release();
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  });
});

describe('instalments and card payments', () => {
  const both = { instalments: true, cardBills: true };
  const listed = () => region('Transactions');
  const pane = () => region('Selected payment');
  const row = (name: RegExp) => within(listed()).getAllByRole('button', { name })[0]!;
  let money: FakeOptions['money'] = both;
  beforeEach(() => {
    money = both;
  });
  async function list(width = 1440, before?: (app: App) => void) {
    const app = await open({ money }, width);
    before?.(app);
    await place(app, 'Transactions');
    await waitFor(() => expect(listed().querySelector('[data-key]')).toBeTruthy());
    return app;
  }

  it('says which instalment a row is, and what of a card payment still waits', async () => {
    await list();
    expect(row(/^Vista Furniture.*Instalment 3 of 3/)).toBeTruthy();
    expect(row(/^Card bills, 3 cards.*₹7,946 waiting for a card statement/)).toBeTruthy();
  });

  const bought = () => within(pane()).getByRole('region', { name: 'Bought on instalments' });
  const current = () => text(bought().querySelector('[aria-current="true"]')!);

  it('lists the purchase and its instalments, and opens another of them', async () => {
    const app = await list();
    await app.user.click(row(/^Vista Furniture.*Instalment 3 of 3/));
    await waitFor(() => expect(current()).toContain('3 of 3'));
    expect(text(bought())).toContain('28 Aug Purchase ₹36,000');
    expect(text(bought())).toContain('10 Sep 1 of 3 ₹12,480.50');
    // The one shown is not a link.
    expect(within(bought()).getAllByRole('button')).toHaveLength(3);
    await app.user.click(within(bought()).getByRole('button', { name: /1 of 3/ }));
    await waitFor(() => expect(current()).toContain('1 of 3'));
    expect(row(/^Vista Furniture.*Instalment 1 of 3/).getAttribute('aria-current')).toBe('true');
    await app.user.click(within(bought()).getByRole('button', { name: /Purchase/ }));
    await waitFor(() => expect(current()).toContain('Purchase'));
  });

  /** The engine's answers about one payment, changed. */
  const answering = (app: App, change: (t: MoneyTransaction) => MoneyTransaction) => {
    const money = app.engine.money;
    const real = money.query.bind(money);
    vi.spyOn(money, 'query').mockImplementation((name, input) => {
      const answer = real(name, input);
      return name === 'transaction' ? change(answer as MoneyTransaction) : answer;
    });
  };

  it('lists the instalments of a purchase that is not known', async () => {
    const app = await list(1440, (app) =>
      answering(app, (t) => ({ ...t, plan: t.plan && { ...t.plan, purchase: null } })),
    );
    await app.user.click(row(/^Vista Furniture.*Instalment 3 of 3/));
    await waitFor(() => expect(current()).toContain('3 of 3'));
    expect(text(bought())).not.toContain('Purchase');
    expect(within(bought()).getAllByRole('button')).toHaveLength(2);
  });

  const paid = () => within(pane()).getByRole('region', { name: 'Cards paid' });
  const COUNTED = 'This pays for card purchases already counted. It counts nowhere.';

  it('says which cards a payment paid and what waits, and opens the card’s side', async () => {
    const app = await list();
    await app.user.click(row(/^Card bills, 3 cards/));
    await waitFor(() => expect(text(paid())).toContain('8 Nov Harbour Card ₹14,200'));
    expect(text(paid())).toContain('8 Nov Northway Signature ₹9,800');
    expect(text(paid())).toContain('9 Nov Northway RuPay ₹3,310');
    expect(text(paid())).toMatch(/Waiting for a card statement ₹7,945\.66 ?$/);
    expect(text(pane())).toContain(COUNTED);
    expect(text(pane())).not.toContain('The other side');
    expect(within(pane()).getByRole('button', { name: 'This was not a transfer' })).toBeTruthy();
    // The card's side is in the card's own list alone, which is shown.
    await app.user.click(within(paid()).getByRole('button', { name: /Northway Signature/ }));
    await waitFor(() => expect(text(pane())).toContain('Northway Signature, ending 6602'));
    expect(screen.getByRole('button', { name: 'Remove filter Northway Signature' })).toBeTruthy();
    expect(text(pane())).toContain('The other sideFrom Harbour Bank');
    // The card's own side counts nowhere for the same reason.
    expect(text(pane())).toContain(COUNTED);
  });

  it('says only what waits where no card statement is in yet', async () => {
    const app = await list();
    await app.user.click(row(/^Card bills\b.*₹4,500 waiting/));
    await waitFor(() => expect(text(paid())).toContain('Waiting for a card statement ₹4,500'));
    expect(within(paid()).queryByRole('button')).toBeNull();
    expect(text(pane())).toContain(COUNTED);
  });

  it('has no line for waiting on a payment the cards account for', async () => {
    const app = await list(1440, (app) =>
      answering(app, (t) => ({ ...t, row: { ...t.row, waiting: null } })),
    );
    await app.user.click(row(/^Card bills, 3 cards/));
    await waitFor(() => expect(text(paid())).toContain('Harbour Card'));
    expect(text(paid())).not.toContain('Waiting');
    expect(text(pane())).toContain(COUNTED);
  });

  it('opens a card’s side from the dialog of a narrow window', async () => {
    const app = await list(390);
    await app.user.click(row(/^Card bills, 3 cards/));
    const cards = await screen.findByRole('region', { name: 'Cards paid' });
    within(cards)
      .getByRole('button', { name: /Northway Signature/ })
      .focus();
    await app.user.keyboard('{Enter}');
    await waitFor(() =>
      expect(text(dialog('Payment received'))).toContain('Northway Signature, ending 6602'),
    );
    await settle();
    expect(dialog('Payment received').contains(document.activeElement)).toBe(true);
  });

  it('reads an older saved copy, which has none of this', async () => {
    const without = <T extends object>(value: T, ...names: string[]) =>
      Object.fromEntries(Object.entries(value).filter(([k]) => !names.includes(k))) as T;
    const older = (r: MoneyRow) => without(r, 'instalment', 'waiting');
    const app = await list(1440, (app) => {
      const money = app.engine.money;
      const real = money.query.bind(money);
      vi.spyOn(money, 'query').mockImplementation((name, input) => {
        const answer = real(name, input);
        if (name === 'transactions') {
          const l = answer as MoneyList;
          return { ...l, days: l.days.map((d) => ({ ...d, rows: d.rows.map(older) })) };
        }
        if (name !== 'transaction') return answer;
        const t = answer as MoneyTransaction;
        return without({ ...t, row: older(t.row) }, 'plan', 'cardsPaid');
      });
    });
    expect(text(listed())).not.toMatch(/Instalment|waiting|undefined/);
    await app.user.click(row(/^Card bills, 3 cards/));
    await waitFor(() =>
      expect(text(pane())).toContain('Money moving between your own accounts. It counts nowhere.'),
    );
    expect(within(pane()).queryByRole('region', { name: 'Cards paid' })).toBeNull();
    await app.user.click(row(/^Vista Furniture/));
    await waitFor(() => expect(text(pane())).toContain('₹12,480.50'));
    expect(within(pane()).queryByRole('region', { name: 'Bought on instalments' })).toBeNull();
  });

  const rowText = (name: RegExp, words: string) =>
    within(row(name)).getByText((_, el) => el?.tagName === 'SMALL' && text(el).includes(words));

  it('lets the line of a waiting payment wrap, and cuts an instalment’s as any other', async () => {
    await list();
    expect(rowText(/^Card bills, 3 cards/, 'waiting').classList).not.toContain('tx-cut');
    expect(rowText(/^Vista Furniture/, 'Instalment').classList).toContain('tx-cut');
  });

  const search = async (app: App, words: string) => {
    await app.user.click(screen.getByRole('searchbox', { name: 'Search all transactions' }));
    await app.user.paste(words);
  };

  it('lists the plan on the credit that made it, with no line as the one shown', async () => {
    const app = await list();
    await search(app, 'merchant');
    await waitFor(() => expect(row(/^Transfer to merchant EMI/)).toBeTruthy());
    await app.user.click(row(/^Transfer to merchant EMI/));
    await waitFor(() => expect(within(bought()).getAllByRole('button')).toHaveLength(4));
    expect(bought().querySelector('[aria-current]')).toBeNull();
  });

  describe('going to another payment from the pane', () => {
    /** The rows brought into view, and the block asked for. */
    let seen: [string | undefined, unknown][] = [];
    beforeEach(() => {
      seen = [];
      Element.prototype.scrollIntoView = function (this: HTMLElement, how?: unknown) {
        seen.push([this.dataset.key, how]);
      };
    });
    afterEach(() => {
      delete (Element.prototype as Partial<Element>).scrollIntoView;
    });
    const keyOf = (name: RegExp) => row(name).closest<HTMLElement>('[data-key]')!.dataset.key;
    const line = (within_: () => HTMLElement, name: RegExp) =>
      within(within_()).getByRole('button', { name });
    async function third(app: App) {
      await app.user.click(row(/^Vista Furniture.*Instalment 3 of 3/));
      await waitFor(() => expect(current()).toContain('3 of 3'));
    }
    const arrived = async (name: RegExp) => {
      await waitFor(() => expect(seen).toHaveLength(1));
      expect(seen[0]).toEqual([keyOf(name), { block: 'center' }]);
    };

    it.each([
      ['an instalment', /1 of 3/, /^Vista Furniture.*Instalment 1 of 3/],
      ['the purchase', /Purchase/, /^Vista Furniture(?!.*Instalment)/],
    ])('brings %s of another month into view once it is there', async (_, button, name) => {
      const app = await list();
      await third(app);
      await app.user.click(line(bought, button));
      await arrived(name);
      // A mouse is given no focus ring.
      expect(document.activeElement).toBe(document.body);
    });

    it('brings the card’s side into view, and gives it the keyboard after Enter', async () => {
      const app = await list();
      await app.user.click(row(/^Card bills, 3 cards/));
      await waitFor(() => expect(text(paid())).toContain('Harbour Card'));
      line(paid, /Harbour Card/).focus();
      await app.user.keyboard('{Enter}');
      await arrived(/^Payment received/);
      expect(document.activeElement).toBe(row(/^Payment received/));
      await app.user.keyboard('{ArrowDown}');
      expect(document.activeElement).not.toBe(row(/^Payment received/));
      expect(document.activeElement?.classList).toContain('hit');
    });

    it('brings one of the other payments into view', async () => {
      const app = await list();
      await app.user.click(row(/^Maple Residency/));
      const others = () => within(pane()).getByRole('region', { name: 'Other payments' });
      await waitFor(() => expect(others()).toBeTruthy());
      line(others, /3 Oct/).focus();
      await app.user.keyboard('{Enter}');
      await arrived(/^Maple Residency/);
      expect(document.activeElement).toBe(row(/^Maple Residency/));
    });

    it('reads further pages until the row is there', async () => {
      money = { ...both, page: 5 };
      const app = await list();
      const found = () => within(listed()).queryByRole('button', { name: /Instalment 3 of 3/ });
      while (!found()) {
        const before = listed().querySelectorAll('[data-key]').length;
        await app.user.click(screen.getByRole('button', { name: 'Show more' }));
        await waitFor(() =>
          expect(listed().querySelectorAll('[data-key]').length).toBeGreaterThan(before),
        );
      }
      await third(app);
      seen = [];
      await app.user.click(line(bought, /1 of 3/));
      await arrived(/^Vista Furniture.*Instalment 1 of 3/);
      expect(current()).toContain('1 of 3');
    });

    it('leaves the list alone once the user has scrolled', async () => {
      const app = await list();
      await third(app);
      fireEvent.click(line(bought, /1 of 3/));
      fireEvent.wheel(listed());
      await waitFor(() => expect(row(/^Vista Furniture.*Instalment 1 of 3/)).toBeTruthy());
      await settle();
      expect(seen).toEqual([]);
      expect(current()).toContain('1 of 3');
    });

    it('does not pull the user back from a row chosen meanwhile', async () => {
      const app = await list();
      await third(app);
      // The row is in another month, so the old list is still here to be pressed.
      fireEvent.click(line(bought, /1 of 3/));
      fireEvent.click(row(/^Maple Residency/));
      await settle();
      expect(seen).toEqual([]);
    });
  });
});

describe('Back on an account’s page', () => {
  it('goes back up to what was pressed, once the list is whole again', async () => {
    const app = await phoneList();
    await app.user.click(
      within(rowsList()).getAllByRole('button', { name: /^Maple Residency/ })[0]!,
    );
    await app.user.click(
      await within(dialog('Maple Residency')).findByRole('button', { name: /, ending 4021$/ }),
    );
    const press = await waitFor(() => {
      const button = document.querySelector<HTMLElement>('[data-at^="cat-"]');
      expect(button).toBeTruthy();
      return button!;
    });
    const page = document.getElementById('scroll')!;
    page.scrollTop = 340;
    let top = 340;
    vi.spyOn(page, 'scrollTop', 'get').mockImplementation(() => top);
    vi.spyOn(page, 'scrollTop', 'set').mockImplementation((to) => (top = to));
    await app.user.click(press);
    const chips = () => within(screen.getByRole('group', { name: 'Filters' }));
    await waitFor(() =>
      expect(chips().getAllByRole('button', { name: /^Remove filter/ }).length).toBeGreaterThan(0),
    );
    top = 900;
    await back();
    await waitFor(() => expect(top).toBe(340));
    expect(document.activeElement?.getAttribute('data-at')).toBe(press.dataset.at);
    vi.restoreAllMocks();
  });

  it('shows all of a narrowed list first, and then leaves the page', async () => {
    const app = await phoneList();
    await app.user.click(
      within(rowsList()).getAllByRole('button', { name: /^Maple Residency/ })[0]!,
    );
    await app.user.click(
      await within(dialog('Maple Residency')).findByRole('button', { name: /, ending 4021$/ }),
    );
    await waitFor(() =>
      expect(screen.getByRole('radio', { name: 'Accounts' }).getAttribute('aria-checked')).toBe(
        'true',
      ),
    );
    await waitFor(() => expect(screen.getByRole('button', { name: 'In and out' })).toBeTruthy());
    const chip = (name: string) =>
      within(screen.getByRole('group', { name: 'Filters' })).queryByRole('button', { name });
    await app.user.click(chip('In and out')!);
    await app.user.click(within(dialog('In and out')).getByRole('button', { name: 'Money out' }));
    await waitFor(() => expect(chip('Remove filter Money out')).toBeTruthy());
    await back();
    await waitFor(() => expect(chip('Remove filter Money out')).toBeNull());
    expect(chip('Dates')).toBeTruthy();
    await back();
    // Opened from a payment in Transactions, it goes back there.
    await waitFor(() =>
      expect(screen.getByRole('radio', { name: 'Transactions' }).getAttribute('aria-checked')).toBe(
        'true',
      ),
    );
  });
});
