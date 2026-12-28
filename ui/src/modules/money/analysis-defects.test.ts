/** What a browser showed to be wrong in Analysis, each held down. */
/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import type { FakeOptions } from '../../test/fake-engine';
import { places, renderApp } from '../../test/render';
import { balanceDrawn, type FlowMonth, flowDrawn } from './chart-line';
import { owedSaid } from './format';
import Minis from './Minis.svelte';
import type { MoneyAnalysisInput } from './types';

type App = Awaited<ReturnType<typeof renderApp>>;
const tab = (name: string) =>
  within(screen.getByRole('radiogroup', { name: 'Transactions' })).getByRole('radio', { name });
const region = (name: string | RegExp) => screen.getByRole('region', { name });
const button = (name: string | RegExp) => screen.getByRole('button', { name });
const said = (span: string) => waitFor(() => expect(screen.getByText(span)).toBeTruthy());
const period = () => within(screen.getByRole('radiogroup', { name: 'Period' }));
const spans = (app: App) =>
  app.engine.calls
    .filter((c) => (c.params as { name?: string })?.name === 'analysis')
    .map((c) => (c.params as { input: MoneyAnalysisInput }).input.span);

async function open(options: FakeOptions = {}, width = 1440): Promise<App> {
  const app = await renderApp({ modules: ['money'], money: {}, ...options }, width);
  await app.user.click(within(places()).getByRole('button', { name: /^Transactions/ }));
  await app.user.click(tab('Analysis'));
  await said(width < 500 ? 'Jun to Nov 2026' : 'June to November 2026');
  return app;
}

describe('the drawing', () => {
  const css = readFileSync('src/lib/design/money.css', 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
  const rule = (on: string) =>
    [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)]
      .filter((m) => m[1]!.split(',').some((s) => s.trim() === on))
      .map((m) => m[2]!)
      .join('');

  it('is not an icon: every chart says its own size and strokes', () => {
    expect(rule('.tx-plot svg')).toMatch(/width: 100%/);
    expect(rule('.tx-plot svg')).toMatch(/height: auto/);
    expect(rule('.tx-plot svg')).toMatch(/stroke: none/);
    expect(rule('.tx-crow .spark')).toMatch(/stroke: none/);
    // Stretched across, its end must stay round.
    expect(rule('.tx-crow .spark path')).toMatch(/vector-effect: non-scaling-stroke/);
  });

  it('shrinks a figure before it breaks one', async () => {
    await open();
    const figures = region('The whole period').querySelectorAll('dd b > span[data-fit]');
    expect(figures).toHaveLength(4);
    expect(rule('.tx-figures b')).toMatch(/white-space: nowrap/);
  });
});

const month = (n: number, more: Partial<FlowMonth> = {}): FlowMonth => ({
  month: `${2025 + Math.floor((n + 11) / 12)}-${String(((n + 11) % 12) + 1).padStart(2, '0')}`,
  state: 'open',
  moneyIn: 2_00_000_00,
  spent: 1_00_000_00,
  beside: 0,
  left: 88_000_00,
  aside: 0,
  stayed: 88_000_00,
  part: null,
  ...more,
});
const twelve = Array.from({ length: 12 }, (_, i) => month(i));
const phone = { width: 300, zoom: 1.2, phone: true };
const wide = { width: 900, zoom: 1, phone: false };

describe('the chart’s words', () => {
  it('puts what was left over in one straight row, or leaves it out', () => {
    const narrow = flowDrawn(twelve, phone);
    expect(narrow.texts.filter((t) => t.cls.startsWith('mfig'))).toEqual([]);
    expect(narrow.note).toBe('Read a month for what was left over.');
    const room = flowDrawn(twelve, wide).texts.filter((t) => t.cls.startsWith('mfig'));
    expect(new Set(room.map((t) => t.y)).size).toBe(1);
    expect(room.at(-1)!.x + 20).toBeLessThan(wide.width);
  });

  it('says the year where more than one is shown', () => {
    const names = flowDrawn(twelve, wide)
      .texts.filter((t) => t.cls === 'mlabel')
      .map((t) => t.text);
    expect(names.slice(0, 3)).toEqual(['Dec 2025', 'Jan 2026', 'Feb']);
  });

  const point = (day: string, amount: number) => ({ day, amount, incomplete: false });
  const of = { from: '2025-12-01', to: '2026-11-30', owed: false, today: '2026-12-26' };

  it('labels days where they are, not before the line begins', () => {
    const drawn = balanceDrawn(
      [point('2026-01-01', 100_00), point('2026-11-30', 200_00)],
      of,
      wide,
    );
    const names = drawn.texts.filter((t) => t.cls === 'mlabel');
    expect(names[0]!.text).toMatch(/^Jan/);
    // March begins 59 days into the 333 drawn.
    const march = names.find((t) => t.text === 'Mar')!;
    const [first, last] = [drawn.points[0]!.x, drawn.points[1]!.x];
    expect((march.x - first) / (last - first)).toBeGreaterThan(59 / 333);
    expect((march.x - first) / (last - first)).toBeLessThan(90 / 333);
  });

  it('says every year of ten, at even steps', () => {
    const drawn = balanceDrawn(
      [point('2017-01-01', 100_00), point('2026-11-30', 200_00)],
      { ...of, from: '2017-01-01' },
      wide,
    );
    const names = drawn.texts.filter((t) => t.cls === 'mlabel').map((t) => t.text);
    expect(names.length).toBeGreaterThan(3);
    for (const name of names) expect(name).toMatch(/^\w{3} 20\d\d$/);
  });

  it('says the scale leaves zero out only where it does', () => {
    const note = (low: number, high: number) =>
      balanceDrawn([point('2026-06-01', low), point('2026-07-01', high)], of, wide).note;
    // A little above nothing, with a tick for it all the same.
    expect(note(1_00_000_00, 9_00_000_00)).toBe('');
    expect(note(8_00_000_00, 9_00_000_00)).toBe('The scale does not start at zero.');
    expect(note(-9_00_000_00, -8_00_000_00)).toBe('');
  });

  it('labels a value once', () => {
    const drawn = balanceDrawn(
      [
        point('2026-06-01', 5_00_000_00),
        point('2026-07-01', 1_00_000_00),
        point('2026-08-01', 1_00_000_00),
      ],
      { ...of, from: '2026-06-01' },
      wide,
    );
    const values = drawn.texts.filter((t) => t.cls === 'vlabel').map((t) => t.text);
    expect(values).toEqual([...new Set(values)]);
  });
});

describe('the arrows', () => {
  it('take the answer’s periods, which stop at the last month with anything', async () => {
    const app = await open();
    await app.user.click(button('Period after'));
    // Six months that would run past December end with it.
    await said('July to December 2026');
    expect(button('Period after').getAttribute('aria-disabled')).toBe('true');
  });

  it('lose no press, either way, and never step from an old answer', async () => {
    const app = await open();
    await app.user.click(period().getByRole('radio', { name: '3 months' }));
    await said('September to November 2026');
    const release = app.engine.hold('module_query');
    for (let n = 0; n < 3; n++) await app.user.click(button('Period before'));
    release();
    await said('December 2025 to February 2026');
    // Each step was taken from the answer before it, so none was repeated or skipped.
    expect(
      spans(app)
        .slice(-3)
        .map((s) => s!.from),
    ).toEqual(['2026-06-01', '2026-03-01', '2025-12-01']);
    const again = app.engine.hold('module_query');
    for (const way of ['before', 'before', 'after']) await app.user.click(button(`Period ${way}`));
    again();
    await said('September to November 2025');
  });
});

describe('From and To', () => {
  const from = () => screen.getByLabelText('From') as HTMLInputElement;
  const to = () => screen.getByLabelText('To') as HTMLInputElement;
  async function custom() {
    const app = await open();
    await app.user.click(period().getByRole('radio', { name: 'Custom' }));
    await waitFor(() => expect(from().value).toBe('2026-06-01'));
    return app;
  }

  it('keeps an emptied field and says so, never putting the old day in its place', async () => {
    const app = await custom();
    const before = spans(app).length;
    await fireEvent.input(to(), { target: { value: '' } });
    await app.user.click(button('Show'));
    expect(screen.getByText('Choose a From and a To date.')).toBeTruthy();
    expect(to().value).toBe('');
    expect(to().getAttribute('aria-invalid')).toBe('true');
    expect(from().getAttribute('aria-invalid')).toBeNull();
    expect(spans(app)).toHaveLength(before);
  });

  it.each(['1999-01-01', '2026-12-01'])('marks the field refused for %s', async (day) => {
    const app = await custom();
    await fireEvent.input(from(), { target: { value: day } });
    await app.user.click(button('Show'));
    const marked = [from(), to()].filter((f) => f.getAttribute('aria-invalid') === 'true');
    expect(marked).toHaveLength(1);
  });

  it('forgets the message once the days are changed otherwise', async () => {
    const app = await custom();
    await fireEvent.input(to(), { target: { value: '' } });
    await app.user.click(button('Show'));
    await app.user.click(button('Period before'));
    await waitFor(() => expect(screen.queryByText('Choose a From and a To date.')).toBeNull());
    await fireEvent.input(from(), { target: { value: '1999-01-01' } });
    await app.user.click(button('Show'));
    await app.user.click(period().getByRole('radio', { name: '6 months' }));
    await app.user.click(period().getByRole('radio', { name: 'Custom' }));
    await waitFor(() => expect(from()).toBeTruthy());
    expect(screen.queryByText('Choose a day from 2000 on.')).toBeNull();
  });
});

describe('the chart on screen', () => {
  it('says aloud all that its tooltip shows', async () => {
    await open();
    const chart = screen.getByRole('slider');
    chart.focus();
    await fireEvent.keyDown(chart, { key: 'End' });
    const value = chart.getAttribute('aria-valuetext')!;
    for (const row of screen.getByRole('tooltip').querySelectorAll('.tx-tip-row b'))
      expect(value).toContain(row.textContent!);
  });

  it('has the keyboard again on Back from what it opened', async () => {
    const app = await open();
    screen.getByRole('slider').focus();
    await app.user.keyboard('{End}{Enter}');
    await waitFor(() => expect(region('Spent in November')).toBeTruthy());
    window.talaria?.handleBack();
    await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('slider')));
  });

  it('keeps its tooltip inside itself under a finger', async () => {
    await open({ device: { platform: 'android' } }, 390);
    await fireEvent.pointerDown(screen.getByRole('slider'), { pointerType: 'touch', clientX: 0 });
    expect(Number.parseFloat(screen.getByRole('tooltip').style.top)).toBeGreaterThan(20);
  });

  it('keeps its room for an account with nothing known', async () => {
    const app = await open({ money: { untold: true } });
    await app.user.click(
      within(screen.getByRole('radiogroup', { name: 'What the chart shows' })).getByRole('radio', {
        name: 'Balance',
      }),
    );
    const empty = screen.getByText('Nothing is known in this period.').parentElement!;
    expect(Number.parseFloat(empty.style.minHeight)).toBeGreaterThanOrEqual(340);
  });
});

describe('a column below nothing', () => {
  it('is drawn and said to be', () => {
    render(Minis, {
      name: 'Net balance by month',
      columns: [
        { month: '2026-10', amount: -50_000_00, state: 'open' },
        { month: '2026-11', amount: 1_00_000_00, state: 'open' },
      ],
      colour: 'var(--accent)',
    });
    const under = button('October 2026, −₹50,000, below zero');
    expect(under.querySelector('i')!.classList.contains('under')).toBe(true);
    expect(Number.parseFloat(under.querySelector('i')!.style.height)).toBeGreaterThan(0);
  });
});

describe('what is owed', () => {
  it('is said in one way', () => {
    expect(owedSaid({ amount: 100_00, owed: true })).toBe('₹100 owed');
    expect(owedSaid({ amount: -100_00, owed: true })).toBe('₹100 in credit');
    expect(owedSaid({ amount: 100_00, owed: false })).toBe('₹100');
  });
});

describe('a refresh from elsewhere', () => {
  it('leaves what is being read, and what is being typed, as they were', async () => {
    const app = await open();
    const chart = screen.getByRole('slider');
    chart.focus();
    await fireEvent.keyDown(chart, { key: 'Home' });
    const asked = spans(app).length;
    app.engine.changed();
    await waitFor(() => expect(spans(app).length).toBeGreaterThan(asked));
    await new Promise((r) => setTimeout(r, 20));
    expect(chart.getAttribute('aria-valuenow')).toBe('0');
    expect(screen.getByRole('tooltip')).toBeTruthy();
    await app.user.click(period().getByRole('radio', { name: 'Custom' }));
    const to = () => screen.getByLabelText('To') as HTMLInputElement;
    await waitFor(() => expect(to().value).toBe('2026-11-30'));
    await fireEvent.input(to(), { target: { value: '' } });
    app.engine.changed();
    await new Promise((r) => setTimeout(r, 60));
    expect(to().value).toBe('');
  });
});

describe('ten years of months', () => {
  it('says the year of every name, at even steps', () => {
    const many = Array.from({ length: 120 }, (_, i) =>
      month(i, { month: `${2017 + Math.floor(i / 12)}-${String((i % 12) + 1).padStart(2, '0')}` }),
    );
    const names = flowDrawn(many, wide)
      .texts.filter((t) => t.cls === 'mlabel')
      .map((t) => t.text);
    for (const name of names) expect(name).toMatch(/^\w{3} 20\d\d$/);
    expect(new Set(names.map((n) => n.slice(0, 3))).size).toBeLessThanOrEqual(2);
  });
});
