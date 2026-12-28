/** Analysis as the user sees it and presses it, against the fake engine. */
import { fireEvent, screen, waitFor, within } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { FakeOptions } from '../../test/fake-engine';
import { dialog, places, renderApp } from '../../test/render';
import { rupees } from './format';
import type { MoneyAnalysis, MoneyAnalysisInput } from './types';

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
const asked = (app: App) =>
  app.engine.calls
    .filter((c) => (c.params as { name?: string })?.name === 'analysis')
    .map((c) => (c.params as { input: MoneyAnalysisInput }).input)
    .at(-1)!;
const period = () => within(screen.getByRole('radiogroup', { name: 'Period' }));
const side = async (app: App, name: string) =>
  app.user.click(
    within(screen.getByRole('radiogroup', { name: 'What the chart shows' })).getByRole('radio', {
      name,
    }),
  );
const said = (span: string) => waitFor(() => expect(screen.getByText(span)).toBeTruthy());

async function open(options: FakeOptions = {}, width = 1440): Promise<App> {
  const app = await renderApp({ modules: ['money'], money: {}, ...options }, width);
  await app.user.click(within(places()).getByRole('button', { name: /^Transactions/ }));
  await waitFor(() => expect(tabs()).toBeTruthy());
  await app.user.click(tab('Analysis'));
  await waitFor(() => expect(figures()).toBeTruthy());
  return app;
}

afterEach(() => vi.restoreAllMocks());

describe('Analysis', () => {
  it('opens on six months with four figures, their change and where the rest went', async () => {
    const app = await open();
    const a = says(app);
    await said('June to November 2026');
    expect(period().getByRole('radio', { name: '6 months' }).getAttribute('aria-checked')).toBe(
      'true',
    );
    for (const name of ['Money in', 'Spent', 'Loans', 'Left over'])
      expect(text(figures())).toContain(name);
    expect(text(figures())).toContain(rupees(a.total.moneyIn));
    expect(text(figures())).toContain(rupees(a.total.left));
    expect(text(figures())).toContain('than before');
    expect(text(figures())).toContain(`${rupees(a.total.aside)} was set aside`);
    expect(text(figures())).toContain('Before is December 2025 to May 2026.');
    expect(region('Every month')).toBeTruthy();
    expect(region('What repeats')).toBeTruthy();
  });

  it('takes another period, steps by its length, and keeps the keyboard', async () => {
    const app = await open();
    await app.user.click(period().getByRole('radio', { name: '3 months' }));
    await said('September to November 2026');
    const before = button('Period before');
    await app.user.click(before);
    await said('June to August 2026');
    expect(document.activeElement).toBe(before);
    expect(asked(app)).toMatchObject({
      kind: 'three',
      span: { from: '2026-06-01', to: '2026-08-31' },
    });
    await app.user.click(period().getByRole('radio', { name: 'Financial year' }));
    await said('2026–27, April to November');
    // December has something in it: the rest of the year, and then nothing further.
    await app.user.click(button('Period after'));
    await said('2026–27, April to December');
    expect(button('Period after').getAttribute('aria-disabled')).toBe('true');
  });

  it('takes days of the user’s own, names the part months and refuses the wrong way', async () => {
    const app = await open();
    await said('June to November 2026');
    await app.user.click(period().getByRole('radio', { name: 'Custom' }));
    const from = () => screen.getByLabelText('From') as HTMLInputElement;
    await waitFor(() => expect(from().value).toBe('2026-06-01'));
    const to = () => screen.getByLabelText('To') as HTMLInputElement;
    await fireEvent.input(from(), { target: { value: '2026-12-01' } });
    await app.user.click(button('Show'));
    expect(screen.getByText('From is after To.')).toBeTruthy();
    await fireEvent.input(from(), { target: { value: '2026-06-05' } });
    await fireEvent.input(to(), { target: { value: '2026-11-12' } });
    await app.user.click(button('Show'));
    await said('5 Jun to 12 Nov 2026');
    expect(screen.getByText('Part of a month: 5 to 30 June and 1 to 12 November.')).toBeTruthy();
  });

  it('says so where there is nothing to compare with', async () => {
    const app = await open();
    await app.user.click(period().getByRole('radio', { name: '12 months' }));
    await said('December 2025 to November 2026');
    expect(says(app, { kind: 'twelve' }).before).toBeNull();
    expect(text(figures())).toContain('No comparison');
    expect(text(figures())).not.toContain('than before');
    expect(screen.queryByText('Change from before')).toBeNull();
  });

  it('says so where statements cover nothing of a period', async () => {
    await open();
    await ownDays('2024-01-01', '2024-03-31');
    await waitFor(() => expect(screen.getByText('No statements cover this period.')).toBeTruthy());
  });

  it('reads the chart by the keyboard, and opens a month on Overview', async () => {
    const app = await open();
    await said('June to November 2026');
    const chart = slider();
    chart.focus();
    await app.user.keyboard('{ArrowRight}');
    expect(chart.getAttribute('aria-valuetext')).toMatch(
      /^June 2026: in ₹.*left over, set aside ₹.*stayed in the bank ₹/,
    );
    await app.user.keyboard('{End}');
    expect(chart.getAttribute('aria-valuetext')).toMatch(/^November 2026/);
    expect(chart.getAttribute('aria-valuenow')).toBe('5');
    expect(text(screen.getByRole('tooltip'))).toContain('Stayed in the bank');
    await app.user.keyboard('{Home}');
    expect(chart.getAttribute('aria-valuenow')).toBe('0');
    await app.user.keyboard('{Enter}');
    await waitFor(() => expect(region('Spent in June')).toBeTruthy());
    await waitFor(() => expect(document.activeElement).toBe(tab('Overview')));
    await back();
    await waitFor(() => expect(figures()).toBeTruthy());
  });

  it('shows a balance of net or of one account, and opens a day of it', async () => {
    const app = await open();
    await side(app, 'Balance');
    const a = says(app);
    const last = a.balance.at(-1)!;
    expect(text(region('Net balance over time'))).toContain(
      `${rupees(last.amount!)} on 30 November`,
    );
    expect(text(region('Net balance over time'))).toContain('than on 31 May');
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
    await waitFor(() => expect(region(/^Net balance on /)).toBeTruthy());
    expect((screen.getByLabelText('Day') as HTMLInputElement).value).toBe('2026-11-30');
  });

  it('lists the balance of each account under the chart, on both sides of it', async () => {
    const app = await open();
    await said('June to November 2026');
    const a = says(app);
    const each = () => region('Balance of each account');
    const rows = () => [...each().querySelectorAll('button')];
    for (const name of ['In and out', 'Balance']) {
      await side(app, name);
      expect(rows().map((r) => r.querySelector('.cn b')!.textContent)).toEqual([
        'Net balance',
        ...a.accounts.filter((c) => !c.old).map((c) => c.name),
        ...a.accounts.filter((c) => c.old).map((c) => c.name),
      ]);
    }
    expect(text(rows()[0]!)).toContain(rupees(a.net.at(-1)!.amount!));
    expect(text(rows()[1]!)).toContain('·· 4021');
    expect(text(each())).toContain('Cards, not in net');
    expect(text(each())).toContain('Loans, not in net');
    expect(rows()[1]!.getAttribute('aria-label')).toMatch(
      /^Harbour Bank, ending 4021, ₹[\d,.]+, ₹[\d,]+ (more|less) than on 31 May\. Show in the chart$/,
    );
  });

  it('lists an account long silent apart from those in net', async () => {
    const app = await open({ money: { old: true } });
    await said('June to November 2026');
    const each = () => text(region('Balance of each account'));
    // It stopped before this period, which so says nothing of it.
    expect(each()).not.toContain('Quayside Savings');
    await app.user.click(period().getByRole('radio', { name: 'Financial year' }));
    await said('2026–27, April to November');
    await app.user.click(button('Period before'));
    await waitFor(() => expect(each()).toContain('Quayside Savings'));
    expect(each()).toContain('as of 30 Sep');
    expect(each().indexOf('Quayside Savings')).toBeGreaterThan(
      each().indexOf('Older accounts, not in net'),
    );
  });

  it('draws the account of a row that is pressed, and marks it, as the menu does', async () => {
    const app = await open();
    await said('June to November 2026');
    const row = (name: RegExp) =>
      within(region('Balance of each account')).getByRole('button', { name });
    const pressed = () =>
      [...region('Balance of each account').querySelectorAll('[aria-pressed="true"]')].map(
        (r) => r.querySelector('.cn b')!.textContent,
      );
    expect(pressed()).toEqual([]);
    await app.user.click(row(/^Harbour Card, /));
    await waitFor(() => expect(region('Harbour Card over time')).toBeTruthy());
    expect(button('Balance of Harbour Card, owed. Change')).toBeTruthy();
    expect(pressed()).toEqual(['Harbour Card']);
    expect(document.activeElement).toBe(row(/^Harbour Card, /));
    await app.user.click(row(/^Net balance, /));
    await waitFor(() => expect(region('Net balance over time')).toBeTruthy());
    expect(pressed()).toEqual(['Net balance']);
    await app.user.click(button('Balance of Net balance. Change'));
    await app.user.click(
      within(dialog('Balance of')).getByRole('button', { name: 'Northway Bank' }),
    );
    await waitFor(() => expect(pressed()).toEqual(['Northway Bank']));
  });

  it('brings the chart back into view when a row is pressed below it', async () => {
    const app = await open();
    await said('June to November 2026');
    const trend = document.querySelector<HTMLElement>('.tx-trend')!;
    const scrolled = vi.fn();
    trend.scrollIntoView = scrolled;
    const top = vi.spyOn(trend, 'getBoundingClientRect');
    const press = (name: RegExp) =>
      app.user.click(within(region('Balance of each account')).getByRole('button', { name }));
    top.mockReturnValue({ top: 40 } as DOMRect);
    await press(/^Harbour Bank, /);
    await waitFor(() => expect(region('Harbour Bank over time')).toBeTruthy());
    expect(scrolled).not.toHaveBeenCalled();
    top.mockReturnValue({ top: -300 } as DOMRect);
    await press(/^Net balance, /);
    await waitFor(() => expect(scrolled).toHaveBeenCalledTimes(1));
  });

  it('lists each bank’s balance of the day beside a point of Net balance alone', async () => {
    const app = await open();
    await said('June to November 2026');
    await side(app, 'Balance');
    slider().focus();
    await app.user.keyboard('{End}');
    const tip = () => text(screen.getByRole('tooltip'));
    expect(tip()).toContain('Harbour Bank₹');
    expect(tip()).toContain('Northway Bank₹');
    expect(tip()).not.toContain('Harbour Card');
    expect(slider().getAttribute('aria-valuetext')).toMatch(/Harbour Bank ₹.*Northway Bank ₹/);
    await app.user.click(
      within(region('Balance of each account')).getByRole('button', { name: /^Harbour Bank, / }),
    );
    await waitFor(() => expect(region('Harbour Bank over time')).toBeTruthy());
    slider().focus();
    await app.user.keyboard('{End}');
    expect(slider().getAttribute('aria-valuetext')).not.toContain('Northway Bank');
  });

  it('says as of which day an amount older than the period’s end is', async () => {
    const app = await open({ money: { late: true } });
    await app.user.click(button('Period after'));
    await said('July to December 2026');
    const bank = within(region('Balance of each account')).getByRole('button', {
      name: /^Northway Bank, /,
    });
    expect(text(bank)).toContain('as of 17 Dec');
    expect(bank.getAttribute('aria-label')).toContain('as of 17 Dec');
  });

  it('keeps the period, side and account while away', async () => {
    const app = await open();
    await app.user.click(period().getByRole('radio', { name: '3 months' }));
    await side(app, 'Balance');
    await app.user.click(tab('Overview'));
    await waitFor(() => expect(region('Where it went')).toBeTruthy());
    await app.user.click(tab('Analysis'));
    await said('September to November 2026');
    expect(region('Net balance over time')).toBeTruthy();
  });

  it('keeps the old chart until the new answer is there', async () => {
    const app = await open();
    await said('June to November 2026');
    const chart = slider();
    const release = app.engine.hold('module_query');
    await app.user.click(period().getByRole('radio', { name: '3 months' }));
    expect(slider()).toBe(chart);
    expect(screen.getByText('June to November 2026')).toBeTruthy();
    release();
    await said('September to November 2026');
    expect(slider()).toBe(chart);
  });

  it('opens a category’s payments for the period, and comes back where it was', async () => {
    const app = await open();
    await said('June to November 2026');
    const page = document.getElementById('scroll')!;
    page.scrollTop = 400;
    const row = () => within(region('Categories')).getByRole('button', { name: /^Groceries, / });
    expect(row().getAttribute('aria-label')).toMatch(/payments?\. June ₹.*November ₹/);
    await app.user.click(row());
    await waitFor(() => expect(region('Transactions').querySelector('[data-key]')).toBeTruthy());
    expect(button('Remove filter Groceries')).toBeTruthy();
    expect(button('Remove filter 1 Jun to 30 Nov')).toBeTruthy();
    await back();
    await waitFor(() => expect(document.activeElement).toBe(row()));
    expect(page.scrollTop).toBe(400);
  });

  it('opens what was paid to one of those paid the most', async () => {
    const app = await open();
    const first = () => within(region('Paid the most')).getAllByRole('button')[0]!;
    const name = first().getAttribute('aria-label')!.split(',')[0]!;
    await app.user.click(first());
    await waitFor(() => expect(button(`Remove filter ${name}`)).toBeTruthy());
    expect(button('Remove filter 1 Jun to 30 Nov')).toBeTruthy();
  });

  it('gives a finger a button under the chart, and lets the page scroll', async () => {
    const app = await open({ device: android }, 390);
    await said('Jun to Nov 2026');
    expect(screen.getByText('Touch the chart to read a month')).toBeTruthy();
    expect(button('Period: 6 months. Change')).toBeTruthy();
    const chart = slider();
    await fireEvent.pointerDown(chart, { pointerType: 'touch', clientX: 0 });
    const opens = () => button(/^Open \w+ on Overview$/);
    expect(opens().textContent).toBe('Open June on Overview');
    // A tap reads; it is the button that opens.
    await fireEvent.click(chart);
    expect(screen.queryByRole('region', { name: /^Spent in/ })).toBeNull();
    // Drawn sideways it reads on; taken over by the page's scrolling, nothing was read.
    await fireEvent.pointerDown(chart, { pointerType: 'touch', clientX: 0 });
    await fireEvent.pointerMove(chart, { pointerType: 'touch', clientX: 5000 });
    expect(opens().textContent).toBe('Open November on Overview');
    await fireEvent.pointerCancel(chart, { pointerType: 'touch' });
    expect(opens().textContent).toBe('Open June on Overview');
    await app.user.click(opens());
    await waitFor(() => expect(region('Spent in June')).toBeTruthy());
  });

  it('keeps what was seen on a phone when the Mac is away, and says what was not', async () => {
    const app = await open({ device: companion }, 390);
    await said('Jun to Nov 2026');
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
  });

  it('starts with one thing to do where there is nothing at all', async () => {
    const app = await renderApp({ modules: ['money'], money: { empty: true } });
    await app.user.click(within(places()).getByRole('button', { name: /^Transactions/ }));
    await app.user.click(tab('Analysis'));
    expect(screen.getByRole('heading', { name: 'No statements yet' })).toBeTruthy();
  });
});

/** Days of the user's own, typed and asked for. */
async function ownDays(from: string, to: string) {
  await fireEvent.click(period().getByRole('radio', { name: 'Custom' }));
  await waitFor(() => expect(screen.getByLabelText('From')).toBeTruthy());
  await fireEvent.input(screen.getByLabelText('From'), { target: { value: from } });
  await fireEvent.input(screen.getByLabelText('To'), { target: { value: to } });
  await fireEvent.click(button('Show'));
}
