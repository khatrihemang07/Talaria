/** What a real phone showed, each held down. */
/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { screen, waitFor, within } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { hideTip, showTip } from '../../lib/tip';
import type { FakeOptions } from '../../test/fake-engine';
import { dialog, places, renderApp } from '../../test/render';

const css = readFileSync('src/lib/design/money.css', 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
const rule = (on: string) =>
  [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)]
    .filter((m) => m[1]!.split(',').some((s) => s.trim() === on))
    .map((m) => m[2]!)
    .join('');

const companion = {
  platform: 'android' as const,
  name: 'Phone',
  role: 'companion' as const,
  engineName: 'Sam’s Mac',
};
async function open(place: string, options: FakeOptions = {}, width = 1440) {
  const app = await renderApp({ modules: ['money'], money: {}, ...options }, width);
  await app.user.click(within(places()).getByRole('button', { name: /^Transactions/ }));
  if (place !== 'Overview')
    await app.user.click(
      within(screen.getByRole('radiogroup', { name: 'Transactions' })).getByRole('radio', {
        name: place,
      }),
    );
  return app;
}
afterEach(() => {
  hideTip();
  vi.restoreAllMocks();
});

describe('a tooltip with large words', () => {
  it('is no wider than its room, and stays on the screen', () => {
    window.innerWidth = 392;
    // Words so large that the tip wants more than the screen has.
    vi.spyOn(HTMLElement.prototype, 'offsetWidth', 'get').mockImplementation(function (
      this: HTMLElement,
    ) {
      return this.classList.contains('tx-tip') ? Number.parseFloat(this.style.maxWidth) || 500 : 0;
    });
    const mark = document.body.appendChild(document.createElement('div'));
    showTip(
      mark,
      { title: 'September 2026', value: '₹94,531 left over' },
      { x: 300, y: 100, within: { left: 26, right: 366 } },
    );
    const tip = screen.getByRole('tooltip');
    const [left, wide] = [tip.style.left, tip.style.maxWidth].map(Number.parseFloat);
    expect(wide).toBeLessThanOrEqual(340);
    expect(left!).toBeGreaterThanOrEqual(8);
    expect(left! + wide!).toBeLessThanOrEqual(384);
    mark.remove();
  });

  it('puts an amount under its name where the two do not fit', () => {
    expect(rule('.tx-tip-row')).toMatch(/flex-wrap: wrap/);
    expect(rule('.tx-tip-row')).not.toMatch(/nowrap/);
    expect(rule('.tx-tip-row b')).toMatch(/white-space: nowrap/);
  });
});

describe('the Overview’s tiles', () => {
  it('are as high as what they hold, and more where there is room to fill', () => {
    expect(rule('.tx-over .beside .tx-tile3')).toMatch(/flex: 1 0 auto/);
  });
});

describe('a list that is being read for another choice', () => {
  const list = () => screen.getByRole('region', { name: 'Transactions' });
  const rows = () => list().querySelector<HTMLElement>('.lscroll')!;

  it('shows its old rows as not current, and not to be pressed', async () => {
    const app = await open('Transactions');
    await waitFor(() => expect(list().querySelector('[data-key]')).toBeTruthy());
    expect(rows().getAttribute('aria-busy')).toBeNull();
    const heading = rows().querySelector('.tx-day span')!.textContent;
    const release = app.engine.hold('module_query');
    await app.user.click(screen.getByRole('button', { name: 'November' }));
    await app.user.click(within(dialog('Month')).getByRole('button', { name: 'All months' }));
    await waitFor(() => expect(rows().getAttribute('aria-busy')).toBe('true'));
    expect(rows().inert).toBe(true);
    // The old rows stay as they were, days and all, until the new ones come.
    expect(rows().querySelector('.tx-day span')!.textContent).toBe(heading);
    release();
    await waitFor(() => expect(rows().getAttribute('aria-busy')).toBeNull());
    expect(rows().inert).toBeFalsy();
  });

  it('dims only what is slow to come, so that nothing flashes', () => {
    expect(rule('.tx-listpane .lscroll[aria-busy="true"]')).toMatch(/opacity/);
    expect(rule('.tx-listpane .lscroll[aria-busy="true"]')).toMatch(
      /transition: opacity \S+ \S+ 0\.\d+s/,
    );
  });
});

describe('Who is this? with the Mac away', () => {
  it('has its buttons off and says so', async () => {
    const app = await open('Overview', { device: companion }, 390);
    await app.user.click(await screen.findByRole('button', { name: 'Who is this?' }));
    const who = () => dialog('Who is this?');
    await waitFor(() => expect(within(who()).getByRole('button', { name: 'Family' })).toBeTruthy());
    app.engine.stop();
    await waitFor(() =>
      expect(within(who()).getByText('Changes are off until your Mac answers.')).toBeTruthy(),
    );
    for (const name of ['Family', 'Something else'])
      expect((within(who()).getByRole('button', { name }) as HTMLButtonElement).disabled).toBe(
        true,
      );
    expect(rule('.tx-cchip:disabled')).toMatch(/opacity/);
  });
});

describe('statements coming from Mail', () => {
  it('stops saying so where the Mac does not answer', async () => {
    const app = await open('Overview', {
      modules: ['mail', 'money'],
      money: { mail: { allowed: true, found: 'some', busy: 'fetching' } },
      device: companion,
    });
    const said = () => screen.queryByText('Getting statements from Mail');
    await waitFor(() => expect(said()).toBeTruthy());
    app.engine.drop();
    app.engine.changed();
    await waitFor(() => expect(said()).toBeNull());
  });
});

describe('a category with large words', () => {
  it('stands apart from the next by more than its own lines do', () => {
    expect(rule(':root[data-large] .tx-crow + .tx-crow')).toMatch(/border-top/);
    expect(rule(':root[data-large] .tx-crow + .tx-crow')).toMatch(/padding-top: 1\dpx/);
  });
});
