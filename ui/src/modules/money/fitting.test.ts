/** What has to be measured: words whose size CSS cannot reckon, as Android draws them larger. */
/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { cleanup, render, screen, waitFor, within } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { places, renderApp } from '../../test/render';
import Minis from './Minis.svelte';

/** The sizes a page without layout cannot have, and the observers that would tell of a change. */
let sizes: Record<string, (element: HTMLElement) => number> = {};
let changed: ((entries: []) => void)[] = [];
const resized = () => {
  for (const tell of changed) tell([]);
};

beforeEach(() => {
  vi.stubGlobal(
    'ResizeObserver',
    class {
      constructor(tell: (entries: []) => void) {
        changed.push(tell);
      }
      observe() {}
      unobserve() {}
      disconnect() {}
    },
  );
  for (const key of ['offsetWidth', 'clientWidth'])
    Object.defineProperty(HTMLElement.prototype, key, {
      configurable: true,
      get(this: HTMLElement) {
        return sizes[key]?.(this) ?? 0;
      },
    });
});
const had = ['offsetWidth', 'clientWidth'].map(
  (key) => [key, Object.getOwnPropertyDescriptor(HTMLElement.prototype, key)] as const,
);
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  sizes = {};
  changed = [];
  for (const [key, own] of had) {
    if (own) Object.defineProperty(HTMLElement.prototype, key, own);
    else delete (HTMLElement.prototype as unknown as Record<string, unknown>)[key];
  }
});

describe('the names under small columns', () => {
  const months = ['2026-04', '2026-05', '2026-06'];
  const draw = () =>
    render(Minis, {
      name: 'Corner Market by month',
      columns: months.map((month) => ({ month, amount: 10_000, state: 'open' as const })),
      colour: 'var(--accent)',
      labels: true,
    });
  const chart = () => screen.getByRole('group', { name: 'Corner Market by month' });
  const widths = (name: number, chartWidth: number) => {
    sizes = {
      offsetWidth: (e) => (e.matches('.m > span') ? name : 0),
      clientWidth: (e) => (e.matches('.tx-minis') ? chartWidth : 0),
    };
  };

  it('are whole where each has its gap, and else their first letters', async () => {
    widths(26, 120);
    draw();
    await waitFor(() => expect(chart().classList.contains('initials')).toBe(false));
    // The words grow, as with Android's text size, and then the room does.
    widths(39, 120);
    resized();
    expect(chart().classList.contains('initials')).toBe(true);
    widths(39, 150);
    resized();
    expect(chart().classList.contains('initials')).toBe(false);
  });
});

describe('the row of places', () => {
  it('keeps the one shown in sight as its words grow, moving the row alone', async () => {
    const app = await renderApp({ modules: ['money'], money: {} }, 390);
    await app.user.click(within(places()).getByRole('button', { name: /^Transactions/ }));
    const row = await screen.findByRole('radiogroup', { name: 'Transactions' });
    await app.user.click(within(row).getByRole('radio', { name: 'Analysis' }));
    await new Promise((r) => setTimeout(r, 20));
    const box = (left: number, right: number) => ({ left, right }) as DOMRect;
    vi.spyOn(row, 'getBoundingClientRect').mockReturnValue(box(20, 370));
    vi.spyOn(
      within(row).getByRole('radio', { name: 'Analysis' }),
      'getBoundingClientRect',
    ).mockReturnValue(box(420, 520));
    const page = document.getElementById('scroll')!;
    page.scrollTop = 40;
    resized();
    expect(row.scrollLeft).toBe(150);
    expect(page.scrollTop).toBe(40);
    expect(page.scrollLeft).toBe(0);
  });
});

describe('a date field', () => {
  // A page without layout cannot show what is cut, so the rules themselves are read.
  const css = readFileSync('src/lib/design/money-accounts.css', 'utf8').replace(
    /\/\*[\s\S]*?\*\//g,
    '',
  );
  const rule = (selector: string) =>
    [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)]
      .filter((m) => m[1]!.split(',').some((s) => s.trim() === selector))
      .map((m) => m[2]!)
      .join('');

  it('is never narrower than its words on Accounts', () => {
    expect(rule('.tx-when .field')).toMatch(/min-width: min-content/);
    expect(rule('.tx-when .field')).toMatch(/width: auto/);
  });
});

describe('an account’s headline balance', () => {
  it('is shrunk to the room of its block, which the words do not decide', async () => {
    const app = await renderApp({ modules: ['money'], money: {} }, 390);
    await app.user.click(within(places()).getByRole('button', { name: /^Transactions/ }));
    await app.user.click(await screen.findByRole('radio', { name: 'Accounts' }));
    await app.user.click(await screen.findByRole('button', { name: /^Harbour Bank, / }));
    // A block is as wide as its room, a figure as its words.
    sizes = {
      offsetWidth: (e) => (e.matches('.tx-ahead .held b > span') ? 500 : 0),
      clientWidth: (e) => (e.matches('.tx-ahead .held b') ? 300 : 0),
    };
    const figure = await waitFor(
      () => document.querySelector<HTMLElement>('.tx-ahead .held b > span')!,
    );
    resized();
    expect(figure.style.fontSize).toBe('60%');
  });
});
