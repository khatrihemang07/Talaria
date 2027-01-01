/** Analysis as the user sees it and presses it, against the fake engine. */
/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { fireEvent, screen, waitFor, within } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import type { FakeOptions } from '../../test/fake-engine';
import { dialog, places, renderApp } from '../../test/render';
import { rupees } from './format';
import type { MoneyAnalysis, MoneyAnalysisInput, MoneyCategory, MoneyListInput } from './types';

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
const back = async () => {
  window.talaria?.handleBack();
  await new Promise((r) => setTimeout(r, 0));
};
const figures = () => region('The whole period');
const button = (name: string | RegExp) => screen.getByRole('button', { name });
const slider = () => screen.getByRole('slider');
const says = (app: App, input: MoneyAnalysisInput = {}) =>
  app.engine.money.query('analysis', input) as MoneyAnalysis;
const inputs = <T>(app: App, name: string) =>
  app.engine.calls
    .filter((c) => (c.params as { name?: string })?.name === name)
    .map((c) => (c.params as { input: T }).input);
const asked = (app: App) => inputs<MoneyAnalysisInput>(app, 'analysis').at(-1)!;
const listed = (app: App) => inputs<MoneyListInput>(app, 'transactions').at(-1)!;
const period = () => within(screen.getByRole('radiogroup', { name: 'Period' }));
const side = async (app: App, name: string) =>
  app.user.click(
    within(screen.getByRole('radiogroup', { name: 'What the chart shows' })).getByRole('radio', {
      name,
    }),
  );
const said = (span: string) => waitFor(() => expect(screen.getByText(span)).toBeTruthy());
const inList = () =>
  waitFor(() => expect(tab('Transactions').getAttribute('aria-checked')).toBe('true'));

async function open(options: FakeOptions = {}, width = 1440): Promise<App> {
  const app = await renderApp({ modules: ['money'], money: {}, ...options }, width);
  await app.user.click(within(places()).getByRole('button', { name: /^Transactions/ }));
  await waitFor(() => expect(figures()).toBeTruthy());
  return app;
}
async function six(options: FakeOptions = {}) {
  const app = await open(options);
  await app.user.click(period().getByRole('radio', { name: 'Last 6 months' }));
  await said('June to 26 December 2026');
  return app;
}
/** Days of the user's own, typed and left. */
async function ownDays(app: App, from: string, to: string) {
  await app.user.click(period().getByRole('radio', { name: 'Custom' }));
  for (const [name, value] of [
    ['From', from],
    ['To', to],
  ] as const) {
    const field = await screen.findByRole('textbox', { name });
    await app.user.clear(field);
    await app.user.type(field, `${value}{Enter}`);
  }
}

describe('a month opened from its column', () => {
  const column = async () => {
    const group = await screen.findByRole('group', { name: 'Spent in each month, by category' });
    return within(group).getAllByRole('button')[0]!;
  };
  const checked = () => period().queryAllByRole('radio', { checked: true });

  it('is no kind’s own, and is left by Back for the period before', async () => {
    const app = await six();
    await app.user.click(await column());
    await said('June 2026');
    expect(checked()).toEqual([]);
    // The keyboard still has a way into the kinds.
    expect(period().getByRole('radio', { name: 'This month' }).getAttribute('tabindex')).toBe('0');
    await back();
    await said('June to 26 December 2026');
    expect(tab('Analysis').getAttribute('aria-checked')).toBe('true');
    expect(checked().map((r) => r.textContent?.trim())).toEqual(['Last 6 months']);
  });

  it('is marked where it is the kind’s own', async () => {
    const app = await open();
    await app.user.click(period().getByRole('radio', { name: 'Last month' }));
    await said('November 2026');
    expect(checked().map((r) => r.textContent?.trim())).toEqual(['Last month']);
    await app.user.click(button('Period before'));
    await said('October 2026');
    expect(checked()).toEqual([]);
  });
});

describe('a period whose last month has no bank statements', () => {
  const line = /has no bank statements yet, so Left over is too low\./;

  it('says so under the figures, and only then', async () => {
    const app = await open();
    // One month says "Not in yet" instead.
    expect(screen.queryByText(line)).toBeNull();
    await app.user.click(period().getByRole('radio', { name: 'Last 6 months' }));
    await said('June to 26 December 2026');
    const last = says(app, { kind: 'six' }).months.at(-1)!;
    const short = last.state === 'partly' && !last.moneyIn;
    expect(!!screen.queryByText(line)).toBe(short);
  });
});

describe('the date sheet of a phone', () => {
  const sheet = async () => {
    const app = await open({ device: android }, 390);
    await app.user.click(button('Period: This month. Change'));
    await app.user.click(within(dialog('Period')).getByRole('button', { name: 'Custom' }));
    await app.user.click(await screen.findByRole('button', { name: 'Choose From' }));
    return { app, inside: within(dialog('From')) };
  };

  it('has the days in sevens, a field to type in and Done', async () => {
    const { inside } = await sheet();
    const days = inside.getByRole('group', { name: 'Day' }).querySelector('.tx-days')!;
    // A class of its own: Apply's `.days` once laid these out in a row.
    expect(days.querySelectorAll('button')).toHaveLength(32);
    const css = readFileSync('src/lib/design/money-analysis.css', 'utf8');
    expect(css).toMatch(/\.tx-ymd \.tx-days \{\s*grid-template-columns: repeat\(7,/);
    // One foot: the days understood, then Done, and no hint, which the field's own words give.
    const done = inside.getByRole('button', { name: 'Done' });
    expect(done.closest('.foot')!.textContent).toMatch(/^1 December 2026 to .*Done$/);
    expect(inside.queryByText(/31 June becomes/)).toBeNull();
    const field = inside.getByRole('textbox', { name: 'Type the first day' });
    expect(field.getAttribute('placeholder')).toBe('may 2026 or 12/6/26');
    expect(css).toMatch(/body\.is-phone \.tx-ymd \.cols \{[^}]*overflow-y: auto/);
    expect(css).toMatch(/body\.is-phone \.tx-ymd \{[^}]*var\(--safe-bottom/);
  });

  it('reads what is typed by the same rules, and says what is no date', async () => {
    const { app, inside } = await sheet();
    const field = () => inside.getByRole('textbox', { name: 'Type the first day' });
    await app.user.clear(field());
    await app.user.type(field(), '5th march 26{Enter}');
    await waitFor(() => expect(asked(app).span?.from).toBe('2026-03-05'));
    await app.user.clear(field());
    await app.user.type(field(), 'soon{Enter}');
    expect(inside.getByRole('alert').textContent).toMatch(/^Not a date/);
  });
});

describe('Analysis', () => {
  it('opens on this month with four figures and how the month goes', async () => {
    const app = await open();
    const a = says(app);
    await said('December 2026, so far');
    expect(period().getByRole('radio', { name: 'This month' }).getAttribute('aria-checked')).toBe(
      'true',
    );
    for (const name of ['Spent', 'Money in', 'Left over', 'Net balance'])
      expect(text(figures())).toContain(name);
    for (const amount of [a.total.spent, a.total.moneyIn, a.total.left])
      expect(text(figures())).toContain(rupees(amount));
    expect(text(figures())).toContain(a.pace!.sentence);
    expect(text(figures())).toContain(a.cover!);
    expect(screen.queryByRole('button', { name: 'Today' })).toBeNull();
    expect(region('What was spent')).toBeTruthy();
    expect(text(region('Categories'))).toContain('Press one to see what is in it');
    expect(region('Largest payments')).toBeTruthy();
    expect(region('Every month')).toBeTruthy();
    expect(screen.queryByRole('region', { name: 'Balance of each account' })).toBeNull();
  });

  it('takes another period, steps by its length, and comes back by Today', async () => {
    const app = await open();
    await app.user.click(period().getByRole('radio', { name: 'Last 3 months' }));
    await said('September to 26 December 2026');
    const before = button('Period before');
    await app.user.click(before);
    const earlier = says(app, { kind: 'three' }).earlier!;
    await waitFor(() => expect(asked(app)).toEqual({ kind: 'three', span: earlier }));
    await app.user.click(button('Today'));
    await said('September to 26 December 2026');
    expect(asked(app)).toEqual({ kind: 'three' });
    await waitFor(() => expect(screen.queryByRole('button', { name: 'Today' })).toBeNull());
  });

  it('opens a category in place, its subcategories and payees, and closes it again', async () => {
    const app = await open();
    const money = app.engine.money;
    const parent = (id: string, name: string, above: string | null) =>
      money.act('category_save', {
        id,
        new: true,
        name,
        colour: 'green',
        icon: 'fork',
        counts: true,
        parent: above,
      });
    parent('food', 'Food', null);
    const old = (money.query('overview', null) as { categories: MoneyCategory[] }).categories;
    for (const id of ['groceries', 'eating_out']) {
      const c = old.find((c) => c.id === id)!;
      money.act('category_save', { ...c, new: false, parent: 'food' });
    }
    app.engine.changed();
    const cats = () => within(region('Categories'));
    const food = () => cats().getByRole('button', { name: /^Food, / });
    await waitFor(() => expect(food()).toBeTruthy());
    expect(food().getAttribute('aria-expanded')).toBe('false');
    // Only top categories stand in the list.
    expect(cats().queryByRole('button', { name: /^Groceries, / })).toBeNull();
    await app.user.click(food());
    expect(food().getAttribute('aria-expanded')).toBe('true');
    expect(text(region('Categories'))).toContain('Press Food again to close it');
    const inside = () => within(cats().getByRole('group', { name: 'In Food' }));
    expect(inside().getByRole('button', { name: /^Groceries, ₹/ })).toBeTruthy();
    expect(inside().getByRole('button', { name: /^Eating out, ₹/ })).toBeTruthy();
    expect(
      inside().getAllByRole('button', { name: /payments?\. Show payments$/ }).length,
    ).toBeGreaterThan(1);
    await app.user.click(food());
    expect(cats().queryByRole('group', { name: 'In Food' })).toBeNull();
    await app.user.click(food());
    await app.user.click(inside().getByRole('button', { name: /^Groceries, ₹/ }));
    await inList();
    expect(listed(app)).toMatchObject({ category: 'groceries', from: '2026-12-01' });
    // Back, it is still open.
    await back();
    await waitFor(() => expect(food().getAttribute('aria-expanded')).toBe('true'));
    await app.user.click(inside().getByRole('button', { name: /All Food payments/ }));
    await inList();
    expect(listed(app)).toMatchObject({ category: 'food' });
  });

  it('says how a longer period changed from the one before', async () => {
    const app = await six();
    const a = says(app, { kind: 'six' });
    // A change for each of the three amounts, and against what, once.
    expect(a.change).toBeTruthy();
    expect(text(figures()).match(/(than|as) before/g)).toHaveLength(3);
    expect(text(figures()).match(/Changes are against /g)).toHaveLength(1);
    if (a.comparedTo) expect(text(figures())).toContain(`up to ${Number(a.comparedTo.slice(8))} `);
  });

  it('takes days of the user’s own and names the part months', async () => {
    const app = await open();
    await ownDays(app, '5 june 2026', '12/11/26');
    await said('5 June 2026 to 12 November 2026');
    expect(asked(app)).toEqual({ kind: 'custom', span: { from: '2026-06-05', to: '2026-11-12' } });
    await side(app, 'In and out');
    expect(screen.getByText('Part of a month: 5 to 30 June and 1 to 12 November.')).toBeTruthy();
  });

  it('says so where statements cover nothing of a period', async () => {
    const app = await open();
    await ownDays(app, '2024', '2024');
    await waitFor(() => expect(screen.getByText('No statements cover this period.')).toBeTruthy());
  });

  it('reads a month day by day by the keyboard, and lists the day opened', async () => {
    const app = await open();
    const chart = slider();
    chart.focus();
    await app.user.keyboard('{ArrowRight}');
    expect(chart.getAttribute('aria-valuetext')).toMatch(
      /^1 December: ₹[\d,.]+ spent, A usual month ₹/,
    );
    await app.user.keyboard('{End}');
    expect(chart.getAttribute('aria-valuetext')).toMatch(/^31 December: ₹[\d,.]+ in a usual month/);
    await app.user.keyboard('{Home}{ArrowRight}{Enter}');
    await inList();
    expect(listed(app)).toMatchObject({ from: '2026-12-02', to: '2026-12-02' });
    await back();
    await waitFor(() => expect(figures()).toBeTruthy());
  });

  it('draws a column a month over longer, and opens the month pressed', async () => {
    const app = await six();
    const cols = () =>
      within(screen.getByRole('group', { name: 'Spent in each month, by category' })).getAllByRole(
        'button',
      );
    expect(cols()).toHaveLength(says(app, { kind: 'six' }).months.length);
    expect(cols()[0]!.getAttribute('aria-label')).toMatch(/^June 2026, spent ₹/);
    await app.user.click(cols()[0]!);
    await said('June 2026');
    expect(asked(app)).toEqual({
      kind: 'last_month',
      span: { from: '2026-06-01', to: '2026-06-30' },
    });
    await app.user.click(period().getByRole('radio', { name: 'Last 6 months' }));
    await said('June to 26 December 2026');
    await app.user.click(cols().at(-1)!);
    await said('December 2026, so far');
    expect(asked(app)).toEqual({ kind: 'this_month' });
  });

  it('lists a category pressed in the keys, with the days shown', async () => {
    const app = await six();
    const key = within(region('What was spent')).getByRole('button', { name: 'Groceries' });
    await app.user.click(key);
    await inList();
    expect(listed(app)).toMatchObject({
      category: 'groceries',
      from: '2026-06-01',
      to: '2026-12-26',
    });
  });

  it('shows a balance of net or of one account, and opens a day of it', async () => {
    const app = await open();
    await side(app, 'Balance');
    const a = says(app);
    expect(text(region('Net balance over time'))).toContain(rupees(a.balance.at(-1)!.amount!));
    await app.user.click(button('Balance of Net balance. Change'));
    await app.user.click(
      within(dialog('Balance of')).getByRole('button', { name: 'Harbour Card, owed' }),
    );
    await waitFor(() => expect(region('Harbour Card over time')).toBeTruthy());
    expect(text(region('Harbour Card over time'))).toContain('owed');
    await waitFor(() =>
      expect(document.activeElement).toBe(button('Balance of Harbour Card, owed. Change')),
    );
    slider().focus();
    await app.user.keyboard('{End}{Enter}');
    await waitFor(() => expect(tab('Accounts').getAttribute('aria-checked')).toBe('true'));
    await waitFor(() =>
      expect(inputs<{ day?: string }>(app, 'balances').at(-1)!.day).toBe(
        says(app, { account: 'acard' }).balance.at(-1)!.day,
      ),
    );
  });

  it('opens Accounts on the day Net balance is of', async () => {
    const app = await open();
    const last = [...says(app).net].reverse().find((p) => p.amount !== null)!;
    const net = button(/^Net balance, ₹.* Open Accounts$/);
    expect(text(net)).toContain(rupees(last.amount!));
    await app.user.click(net);
    await waitFor(() => expect(tab('Accounts').getAttribute('aria-checked')).toBe('true'));
    await waitFor(() =>
      expect(inputs<{ day?: string }>(app, 'balances').at(-1)!.day).toBe(last.day),
    );
  });

  it('opens a category’s payments, and comes back where it was', async () => {
    const app = await six();
    const page = document.getElementById('scroll')!;
    page.scrollTop = 400;
    const cats = () => within(region('Categories'));
    await app.user.click(cats().getByRole('button', { name: /^Groceries, / }));
    const row = () => cats().getByRole('button', { name: /All Groceries payments/ });
    await app.user.click(row());
    await inList();
    expect(listed(app)).toMatchObject({ category: 'groceries', from: '2026-06-01' });
    await back();
    await waitFor(() => expect(document.activeElement).toBe(row()));
    expect(page.scrollTop).toBe(400);
  });

  it('opens what was paid to one of those paid the most', async () => {
    const app = await open();
    const first = says(app).payees[0]!;
    await app.user.click(within(region('Paid the most')).getAllByRole('button')[0]!);
    await inList();
    expect(listed(app)).toMatchObject({ payee: first.face.id, from: '2026-12-01' });
  });

  it('opens the list at one of the largest payments', async () => {
    const app = await open();
    const first = says(app).largest[0]!;
    const row = within(region('Largest payments')).getAllByRole('button')[0]!;
    expect(text(row)).toContain(rupees(first.amount));
    await app.user.click(row);
    await inList();
    await waitFor(() =>
      expect(inputs<MoneyListInput>(app, 'transactions').at(-1)!.from).toBeUndefined(),
    );
  });

  it('lists what is not counted as spent apart', async () => {
    const app = await open();
    expect(screen.queryByText('Not counted as spent')).toBeNull();
    const food = app.engine.money.query('overview', null) as {
      categories: { id: string; name: string; colour: string; icon: string }[];
    };
    const groceries = food.categories.find((c) => c.id === 'groceries')!;
    app.engine.money.act('category_save', { ...groceries, new: false, counts: false });
    app.engine.changed();
    await waitFor(() => expect(screen.getByText('Not counted as spent')).toBeTruthy());
    expect(button(/^Groceries, ₹[\d,.]+, not counted as spent/)).toBeTruthy();
  });

  it('shows one payee beside Every month only once its row is pressed', async () => {
    const app = await open();
    const pane = () => screen.queryByRole('region', { name: 'Selected payee' });
    const rows = () => [...region('What repeats').querySelectorAll<HTMLElement>('.tx-mrow')];
    await waitFor(() => expect(rows().length).toBeGreaterThan(0));
    expect(pane()).toBeNull();
    await app.user.click(rows()[0]!);
    await waitFor(() => expect(pane()).toBeTruthy());
    await app.user.click(within(pane()!).getByRole('button', { name: 'Close' }));
    expect(pane()).toBeNull();
    expect(document.activeElement).toBe(rows()[0]);
    await app.user.click(rows()[1]!);
    await waitFor(() => expect(pane()).toBeTruthy());
    await app.user.keyboard('{Escape}');
    expect(pane()).toBeNull();
  });

  it('opens sorting from the line at the foot', async () => {
    const app = await open();
    await app.user.click(button(/^Sort \d+ payees/));
    expect(dialog('Sort payees')).toBeTruthy();
  });

  it('gives a finger a button under the chart, and lets the page scroll', async () => {
    const app = await open({ device: android }, 390);
    expect(screen.getByText('Touch the chart to read a day')).toBeTruthy();
    expect(button('Period: This month. Change')).toBeTruthy();
    const chart = slider();
    await fireEvent.pointerDown(chart, { pointerType: 'touch', clientX: 0 });
    const opens = () => button(/^See payments on /);
    expect(opens().textContent).toBe('See payments on 1 December');
    // A tap reads; it is the button that opens.
    await fireEvent.click(chart);
    expect(tab('Analysis').getAttribute('aria-checked')).toBe('true');
    await app.user.click(opens());
    await inList();
  });

  it('keeps the period and the side while away', async () => {
    const app = await open();
    await app.user.click(period().getByRole('radio', { name: 'Last 3 months' }));
    await side(app, 'Balance');
    await app.user.click(tab('Accounts'));
    await app.user.click(tab('Analysis'));
    await said('September to 26 December 2026');
    expect(region('Net balance over time')).toBeTruthy();
  });

  it('keeps the old chart until the new answer is there', async () => {
    const app = await six();
    const chart = () => screen.getByRole('group', { name: 'Spent in each month, by category' });
    const first = chart();
    const release = app.engine.hold('module_query');
    await app.user.click(period().getByRole('radio', { name: 'Last 3 months' }));
    expect(chart()).toBe(first);
    expect(screen.getByText('June to 26 December 2026')).toBeTruthy();
    release();
    await said('September to 26 December 2026');
    expect(chart()).toBe(first);
  });

  it('keeps what was seen on a phone when the Mac is away, and says what was not', async () => {
    const app = await open({ device: companion }, 390);
    app.engine.stop();
    await waitFor(() => expect(screen.getByText(/Your Mac is not answering/)).toBeTruthy());
    expect(figures()).toBeTruthy();
    await app.user.click(button('Period before'));
    await waitFor(() =>
      expect(screen.getAllByText('That is not in the saved copy.').length).toBeGreaterThan(0),
    );
    expect(screen.queryByRole('region', { name: 'The whole period' })).toBeNull();
  });

  it('has no balance to draw where nothing says one', async () => {
    const app = await open({ money: { untold: true } });
    await side(app, 'Balance');
    expect(text(region('Net balance over time'))).toContain('Nothing is known in this period.');
    expect(screen.queryByRole('slider')).toBeNull();
    expect(text(figures())).toContain('Not known');
  });

  it('starts with one thing to do where there is nothing at all', async () => {
    const app = await renderApp({ modules: ['money'], money: { empty: true } });
    await app.user.click(within(places()).getByRole('button', { name: /^Transactions/ }));
    expect(await screen.findByRole('heading', { name: 'No statements yet' })).toBeTruthy();
  });
});
