/** What a browser showed to be wrong, each held down. */
/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { fireEvent, screen, waitFor, within } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { FakeOptions } from '../../test/fake-engine';
import { dialog, places, renderApp } from '../../test/render';
import { load } from './adapter';
import { spanSaid } from './analysis-words';
import { viewOf } from './view';

type App = Awaited<ReturnType<typeof renderApp>>;
const android = { platform: 'android' as const };

const tabs = () => screen.getByRole('radiogroup', { name: 'Transactions' });
const tab = (name: string) => within(tabs()).getByRole('radio', { name });
const region = (name: string | RegExp) => screen.getByRole('region', { name });
const text = (el: Element) => el.textContent?.replace(/\s+/g, ' ') ?? '';
const back = async () => {
  window.talaria?.handleBack();
  await new Promise((r) => setTimeout(r, 0));
};
const listed = () => region('Transactions');
const shownList = () => waitFor(() => expect(listed().querySelector('[data-key]')).toBeTruthy());
// The chosen row, which Tab reaches.
const firstRow = () => listed().querySelector<HTMLElement>('.tx-row .hit[tabindex="0"]')!;

async function open(place: string, options: FakeOptions = {}, width = 1440): Promise<App> {
  const app = await renderApp({ modules: ['money'], money: {}, ...options }, width);
  await app.user.click(within(places()).getByRole('button', { name: /^Transactions/ }));
  await waitFor(() => expect(tabs()).toBeTruthy());
  if (place !== 'Overview') await app.user.click(tab(place));
  return app;
}
afterEach(() => {
  vi.restoreAllMocks();
  // @ts-expect-error jsdom has none of its own.
  delete Element.prototype.scrollIntoView;
});

describe('a day the engine refuses', () => {
  async function monthSheet(app: App) {
    await shownList();
    await app.user.click(screen.getByRole('button', { name: 'November' }));
    return () => dialog('Month');
  }

  it.each([
    ['1999-01-01', 'Choose a day from 2000 on.'],
    ['2101-01-01', 'Choose a day up to 2100.'],
  ])('is refused in the sheet: %s', async (day, reason) => {
    const app = await open('Transactions');
    const month = await monthSheet(app);
    await fireEvent.input(within(month()).getByLabelText('From'), { target: { value: day } });
    await app.user.click(within(month()).getByRole('button', { name: 'Show' }));
    expect(text(month())).toContain(reason);
  });

  it('refuses a day that is not real, which a field gives as nothing', async () => {
    const app = await open('Transactions');
    const month = await monthSheet(app);
    const from = within(month()).getByLabelText('From') as HTMLInputElement;
    Object.defineProperty(from, 'validity', { value: { badInput: true } });
    await app.user.click(within(month()).getByRole('button', { name: 'Show' }));
    expect(text(month())).toContain('That is not a whole, real date.');
  });

  it('is dropped from a remembered view', () => {
    expect(viewOf({ tfrom: '1999-01-01', tto: '2026-02-31' })).not.toMatchObject({
      tfrom: expect.anything(),
    });
    expect(viewOf({ tfrom: '1999-01-01', tto: '2026-02-31' }).tto).toBeUndefined();
    expect(viewOf({ day: '1999-03-15' }).day).toBeUndefined();
    expect(viewOf({ tfrom: '2026-11-10', tto: '2026-11-01' }).tfrom).toBeUndefined();
    const custom = viewOf({ period: 'custom', span: { from: '1999-01-01', to: '2026-01-01' } });
    expect([custom.period, custom.span]).toEqual([undefined, undefined]);
  });

  it.each([
    ['transactions', { tmonth: '2026-10' }, 'transactions'],
    ['balances', { day: '2026-10-31' }, 'balances'],
    ['analysis', { period: 'three' }, 'analysis'],
    ['overview', { month: '2026-10' }, 'overview'],
  ])('never locks %s, which falls back to its default', async (place, state, name) => {
    const inputs: unknown[] = [];
    const query = async (asked: string, input?: unknown) => {
      if (asked === name) {
        inputs.push(input);
        if (inputs.length === 1) {
          const { ApiError } = await import('../../lib/client/client');
          throw new ApiError('validation', 'That is not a date.');
        }
      }
      if (asked === 'overview') return { month: { month: '2026-11' } };
      if (asked === 'balances') return { day: '2026-11-30', today: '2026-12-26' };
      return { days: [], next: null };
    };
    await load(query, { filter: '', pages: 1, state: { place, ...state } });
    expect(inputs).toHaveLength(2);
    expect(inputs[1]).not.toEqual(inputs[0]);
  });
});

describe('the day typed in Balances', () => {
  const field = () => screen.getByLabelText('Day') as HTMLInputElement;
  const net = () => text(region(/^Net balance on /));
  async function balances() {
    const app = await open('Balances');
    await waitFor(() => expect(field().value).toBe('2026-11-30'));
    return app;
  }
  /** As a browser does it: a change at every valid day passed on the way. */
  const typed = async (values: string[]) => {
    field().focus();
    await fireEvent.keyDown(field(), { key: '2' });
    for (const value of values) await fireEvent.change(field(), { target: { value } });
  };

  it('is applied on Enter or on leaving, and not while typed', async () => {
    await balances();
    await typed(['2026-06-01', '0002-06-01', '2025-06-01']);
    expect(net()).toContain('on 30 November');
    await fireEvent.keyDown(field(), { key: 'Enter' });
    await waitFor(() => expect(net()).toContain('on 1 June 2025'));
    await typed(['2026-10-15']);
    await fireEvent.blur(field());
    await waitFor(() => expect(net()).toContain('on 15 October'));
  });

  it.each([
    ['2027-06-01', 'Balances go up to today.'],
    ['1999-03-15', 'Choose a day from 2000 on.'],
  ])('is put back with why where it cannot be: %s', async (value, reason) => {
    await balances();
    await typed(['2026-06-01', value]);
    await fireEvent.blur(field());
    expect(screen.getByText(reason)).toBeTruthy();
    expect(field().value).toBe('2026-11-30');
    expect(net()).toContain('on 30 November');
  });

  it('is put back where it is not real', async () => {
    await balances();
    await typed([]);
    Object.defineProperty(field(), 'validity', { value: { badInput: true }, configurable: true });
    await fireEvent.blur(field());
    expect(screen.getByText('That is not a whole, real date.')).toBeTruthy();
    expect(field().value).toBe('2026-11-30');
  });
});

describe('Back', () => {
  const page = () => document.getElementById('scroll')!;
  /** The header's places must not be scrolled to, which on a phone would undo where one was. */
  function watched() {
    const scrolled: Element[] = [];
    Element.prototype.scrollIntoView = function (this: Element) {
      scrolled.push(this);
    };
    return () => scrolled.filter((e) => e.closest('.tx-places'));
  }

  it.each([390, 1440])('returns to the row and the height on Overview at %i', async (width) => {
    const app = await open('Overview', width < 500 ? { device: android } : {}, width);
    const header = watched();
    const row = () => within(region('Where it went')).getByRole('button', { name: /Groceries/ });
    page().scrollTop = 900;
    row().focus();
    await app.user.keyboard('{Enter}');
    await shownList();
    await waitFor(() => expect(document.activeElement).toBe(firstRow()));
    await back();
    await waitFor(() => expect(document.activeElement).toBe(row()));
    expect(page().scrollTop).toBe(900);
    expect(header()).toEqual([]);
  });

  it('puts the keyboard in the list from See payments', async () => {
    const app = await open('Overview');
    screen.getByRole('button', { name: 'See payments' }).focus();
    await app.user.keyboard('{Enter}');
    await shownList();
    await waitFor(() => expect(document.activeElement).toBe(firstRow()));
  });

  it('returns to the account pressed in Balances, once it is read again', async () => {
    const app = await open('Balances', { device: android }, 390);
    const header = watched();
    const row = () =>
      within(region('Bank accounts')).getByRole('button', { name: /^Harbour Bank/ });
    await waitFor(() => expect(row()).toBeTruthy());
    page().scrollTop = 340;
    await app.user.click(row());
    await shownList();
    const release = app.engine.hold('module_query');
    await back();
    page().scrollTop = 0;
    release();
    await waitFor(() => expect(document.activeElement).toBe(row()));
    expect(page().scrollTop).toBe(340);
    expect(header()).toEqual([]);
  });
});

describe('smaller things', () => {
  it('writes nothing under 12px in what a day, a figure or a row adds', () => {
    const css = readFileSync('src/lib/design/money.css', 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
    const rules = [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)].map((m) => ({
      on: m[1]!.split(',').map((s) => s.trim()),
      body: m[2]!,
    }));
    for (const small of [
      '.tx-dleft small',
      '.tx-dbal small',
      '.tx-brow .who small',
      '.tx-figures small',
      '.tx-prow .who small',
    ])
      expect(
        rules.some((r) => r.on.includes(small) && r.body.includes('font-size: max(12px')),
        small,
      ).toBe(true);
  });

  it('says one word for a net balance not all known, under the tile’s figure', async () => {
    const app = await open('Overview', { money: { late: true } });
    const chart = screen.getByRole('group', { name: 'Spent in each month, by category' });
    await app.user.click(within(chart).getByRole('button', { name: /^December 2026/ }));
    await waitFor(() => expect(region('Spent in December')).toBeTruthy());
    const tile = region('Net balance');
    expect(text(tile.querySelector('.tl small')!)).toBe('Net balance, 26 Dec');
    expect(within(tile).getByText('Incomplete')).toBeTruthy();
    await app.user.click(
      within(tile).getByRole('button', { name: /, incomplete, .*Open Balances$/ }),
    );
    await waitFor(() =>
      expect(text(region(/^Net balance on /))).toContain('Net balance, incomplete on 26 December'),
    );
  });

  it('says one day once', async () => {
    const app = await open('Transactions');
    await shownList();
    await app.user.click(screen.getByRole('button', { name: 'November' }));
    for (const name of ['From', 'To'])
      await fireEvent.input(within(dialog('Month')).getByLabelText(name), {
        target: { value: '2026-11-10' },
      });
    await app.user.click(within(dialog('Month')).getByRole('button', { name: 'Show' }));
    await waitFor(() => expect(screen.getByRole('button', { name: '10 Nov' })).toBeTruthy());
    expect(spanSaid({ from: '2026-06-10', to: '2026-06-10' })).toBe('10 Jun 2026');
  });

  it('says that an account has no payments', async () => {
    const app = await open('Transactions');
    await shownList();
    await app.user.click(screen.getByRole('button', { name: 'Account' }));
    await app.user.click(within(dialog('Account')).getByRole('button', { name: 'Northway Bank' }));
    await waitFor(() => expect(screen.getByText('Northway Bank has no payments')).toBeTruthy());
    expect(screen.queryByText('Nothing matches')).toBeNull();
  });

  it('says a row’s endings and one bill in its name', async () => {
    await open('Balances', { money: { shared: true } });
    await waitFor(() =>
      expect(
        screen.getByRole('button', {
          name: /^Northway RuPay and Northway Signature, ending 6619 and 6602, one bill, /,
        }),
      ).toBeTruthy(),
    );
    expect(screen.getByRole('button', { name: /^Harbour Bank, ending 4021, / })).toBeTruthy();
  });
});
