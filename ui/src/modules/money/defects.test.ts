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
  if (place !== 'Analysis') await app.user.click(tab(place));
  return app;
}
afterEach(() => {
  vi.restoreAllMocks();
  // @ts-expect-error jsdom has none of its own.
  delete Element.prototype.scrollIntoView;
});

describe('a day the engine refuses', () => {
  it.each(['1999', '2101', '31/13/26'])('is refused under Dates: %s', async (typed) => {
    const app = await open('Transactions');
    await shownList();
    await app.user.click(screen.getByRole('button', { name: 'Dates' }));
    const days = () => screen.getByRole('dialog', { name: 'Dates' });
    await app.user.type(within(days()).getByRole('textbox', { name: 'From' }), `${typed}{Enter}`);
    expect(within(days()).getByRole('alert').textContent).toBeTruthy();
    expect(screen.queryByRole('button', { name: /^Remove filter/ })).toBeNull();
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
    ['transactions', { category: 'gone' }, 'transactions'],
    ['balances', { day: '2026-10-31' }, 'balances'],
    ['analysis', { period: 'three' }, 'analysis'],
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

describe('the day typed in Accounts', () => {
  const field = () => screen.getByLabelText('Day') as HTMLInputElement;
  const net = () => text(region(/^Net balance on /));
  async function accounts() {
    const app = await open('Accounts');
    await waitFor(() => expect(field().value).toBe('2026-12-26'));
    return app;
  }
  /** As a browser does it: a change at every valid day passed on the way. */
  const typed = async (values: string[]) => {
    field().focus();
    await fireEvent.keyDown(field(), { key: '2' });
    for (const value of values) await fireEvent.change(field(), { target: { value } });
  };

  it('is applied on Enter or on leaving, and not while typed', async () => {
    await accounts();
    await typed(['2026-06-01', '0002-06-01', '2025-06-01']);
    expect(net()).toContain('Net balance today');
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
    await accounts();
    await typed(['2026-06-01', value]);
    await fireEvent.blur(field());
    expect(screen.getByText(reason)).toBeTruthy();
    expect(field().value).toBe('2026-12-26');
    expect(net()).toContain('Net balance today');
  });

  it('is put back where it is not real', async () => {
    await accounts();
    await typed([]);
    Object.defineProperty(field(), 'validity', { value: { badInput: true }, configurable: true });
    await fireEvent.blur(field());
    expect(screen.getByText('That is not a whole, real date.')).toBeTruthy();
    expect(field().value).toBe('2026-12-26');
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

  it.each([390, 1440])('returns to the row and the height on Analysis at %i', async (width) => {
    const app = await open('Analysis', width < 500 ? { device: android } : {}, width);
    const header = watched();
    const cats = () => within(region('Categories'));
    await app.user.click(await waitFor(() => cats().getByRole('button', { name: /^Groceries, / })));
    const row = () => cats().getByRole('button', { name: /All Groceries payments/ });
    await waitFor(() => expect(row()).toBeTruthy());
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

  it('returns to the account pressed in Accounts, once it is read again', async () => {
    const app = await open('Accounts', { device: android }, 390);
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
    const css = ['money', 'money-list', 'money-accounts']
      .map((f) => readFileSync(`src/lib/design/${f}.css`, 'utf8'))
      .join('')
      .replace(/\/\*[\s\S]*?\*\//g, '');
    const rules = [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)].map((m) => ({
      on: m[1]!.split(',').map((s) => s.trim()),
      body: m[2]!,
    }));
    for (const small of [
      '.tx-dleft small',
      '.tx-dnet',
      '.tx-brow small',
      '.tx-figures small',
      '.tx-prow .who small',
    ])
      expect(
        rules.some((r) => r.on.includes(small) && r.body.includes('font-size: max(12px')),
        small,
      ).toBe(true);
  });

  it('says that a net balance is not all known, and opens Accounts on its day', async () => {
    const app = await open('Analysis', { money: { late: true } });
    const net = await screen.findByRole('button', {
      name: /^Net balance, about ₹.*, statements up to 17 December\..* Open Accounts$/,
    });
    await app.user.click(net);
    await waitFor(() =>
      expect(text(region(/^Net balance on /))).toContain('Statements go up to 17 December'),
    );
  });

  it('says one day once', async () => {
    const app = await open('Transactions');
    await shownList();
    await app.user.click(screen.getByRole('button', { name: 'Dates' }));
    const days = () => screen.getByRole('dialog', { name: 'Dates' });
    for (const name of ['From', 'To'])
      await app.user.type(within(days()).getByRole('textbox', { name }), '10/11/26{Enter}');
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
});
