/** The last browser check's findings, each held down. */
/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { fireEvent, screen, waitFor, within } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { FakeOptions } from '../../test/fake-engine';
import { dialog, places, renderApp } from '../../test/render';

type App = Awaited<ReturnType<typeof renderApp>>;
const android = { platform: 'android' as const };
const tab = (name: string) =>
  within(screen.getByRole('radiogroup', { name: 'Transactions' })).getByRole('radio', { name });
const region = (name: string | RegExp) => screen.getByRole('region', { name });
const text = (el: Element) => el.textContent?.replace(/\s+/g, ' ') ?? '';
const button = (name: string | RegExp) => screen.getByRole('button', { name });
const said = (span: string) => waitFor(() => expect(screen.getByText(span)).toBeTruthy());
const period = () => within(screen.getByRole('radiogroup', { name: 'Period' }));
const from = () => screen.getByLabelText('From') as HTMLInputElement;
const to = () => screen.getByLabelText('To') as HTMLInputElement;

async function open(place: string, options: FakeOptions = {}, width = 1440): Promise<App> {
  const app = await renderApp({ modules: ['money'], money: {}, ...options }, width);
  await app.user.click(within(places()).getByRole('button', { name: /^Transactions/ }));
  if (place !== 'Overview') await app.user.click(tab(place));
  return app;
}
async function analysis(options: FakeOptions = {}, width = 1440) {
  const app = await open('Analysis', options, width);
  await said(width < 500 ? 'Jun to Nov 2026' : 'June to November 2026');
  return app;
}
const balance = (app: App) =>
  app.user.click(
    within(screen.getByRole('radiogroup', { name: 'What the chart shows' })).getByRole('radio', {
      name: 'Balance',
    }),
  );
async function ownDays(app: App, first: string, last: string) {
  await app.user.click(period().getByRole('radio', { name: 'Custom' }));
  await waitFor(() => expect(from()).toBeTruthy());
  await fireEvent.input(from(), { target: { value: first } });
  await fireEvent.input(to(), { target: { value: last } });
  await app.user.click(button('Show'));
}
const headline = () => text(document.querySelector('.tx-trend .said')!);
afterEach(() => vi.restoreAllMocks());

describe('the balance headline', () => {
  it('says incomplete where its last point is', async () => {
    const app = await analysis({ money: { late: true } });
    await balance(app);
    expect(headline()).not.toContain('incomplete');
    await app.user.click(button('Period after'));
    await said('July to December 2026');
    expect(headline()).toMatch(/ on 26 December, incomplete, ₹[\d,]+ (more|less) than on /);
  });

  it('says it where the first is, as the difference is then not to be trusted', async () => {
    const app = await analysis();
    await balance(app);
    // Northway Bank's statements begin in January.
    await ownDays(app, '2025-10-01', '2026-03-31');
    await said('October 2025 to March 2026');
    expect(headline()).toMatch(/than on 30 September 2025, incomplete\.$/);
  });
});

describe('an account with nothing known', () => {
  it('is as high as the chart it takes the place of', async () => {
    vi.spyOn(HTMLElement.prototype, 'clientHeight', 'get').mockImplementation(function (
      this: HTMLElement,
    ) {
      return this.classList.contains('tx-course') ? 517 : 0;
    });
    const app = await analysis();
    await balance(app);
    await ownDays(app, '2025-08-01', '2025-10-31');
    await said('August to October 2025');
    await app.user.click(button('Balance of Net balance. Change'));
    await app.user.click(
      within(dialog('Balance of')).getByRole('button', { name: 'Northway Bank' }),
    );
    const empty = await waitFor(() => screen.getByText('Nothing is known in this period.'));
    expect(empty.closest<HTMLElement>('.tx-noplot')!.style.minHeight).toBe('517px');
  });
});

describe('Back to a chart read by a finger', () => {
  const read = () => fireEvent.pointerDown(screen.getByRole('slider'), { pointerType: 'touch' });

  it.each([
    ['a month on Overview', false, /^Open June on Overview$/, /^Spent in June/],
    ['a day in Balances', true, /^Open Balances on /, /^Net balance on /],
  ])('has the reading and its button again from %s', async (_, sided, opens, there) => {
    const app = await analysis({ device: android }, 390);
    if (sided) await balance(app);
    await read();
    const value = screen.getByRole('slider').getAttribute('aria-valuetext');
    await app.user.click(button(opens));
    await waitFor(() => expect(region(there)).toBeTruthy());
    window.talaria?.handleBack();
    await waitFor(() => expect(document.activeElement).toBe(button(opens)));
    expect(screen.getByRole('slider').getAttribute('aria-valuetext')).toBe(value);
    expect(document.querySelector('.tx-plot .vguide')).toBeTruthy();
  });
});

describe('a message over From and To', () => {
  it('goes as soon as a field is changed', async () => {
    const app = await analysis();
    await ownDays(app, '2026-12-01', '2026-11-01');
    expect(screen.getByText('From is after To.')).toBeTruthy();
    await fireEvent.input(from(), { target: { value: '2026-06-01' } });
    expect(screen.queryByText('From is after To.')).toBeNull();
    expect(to().getAttribute('aria-invalid')).toBeNull();
    await fireEvent.input(to(), { target: { value: '' } });
    await app.user.click(button('Show'));
    await fireEvent.keyDown(to(), { key: '3' });
    expect(screen.queryByText('Choose a From and a To date.')).toBeNull();
  });
});

describe('the Overview’s small columns', () => {
  it('start and end at the same place in every tile', () => {
    const css = readFileSync('src/lib/design/money.css', 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
    const rule = [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)]
      .filter((m) => m[1]!.trim() === '.tx-tile3 .tx-minis')
      .map((m) => m[2]!)
      .join('');
    // A width of their own, at the tile's end, whether or not the figure pushes them under it.
    expect(rule).toMatch(/flex: 0 1 \d+px/);
    expect(rule).toMatch(/margin-left: auto/);
  });
});

describe('Escape in a date field', () => {
  const esc = (field: HTMLElement) => fireEvent.keyDown(field, { key: 'Escape' });
  const tabs = () => screen.queryByRole('radiogroup', { name: 'Transactions' });

  it('puts Balances’ day back and stays, and only then goes back', async () => {
    const app = await open('Balances', { device: android }, 390);
    const day = () => screen.getByLabelText('Day') as HTMLInputElement;
    await waitFor(() => expect(day().value).toBe('2026-11-30'));
    day().focus();
    await fireEvent.keyDown(day(), { key: '1' });
    day().value = '2026-06-01';
    await esc(day());
    expect(day().value).toBe('2026-11-30');
    expect(tabs()).toBeTruthy();
    await esc(day());
    await waitFor(() => expect(tabs()).toBeNull());
    expect(app).toBeTruthy();
  });

  it('puts the list’s From and To back and keeps its menu, and only then closes it', async () => {
    const app = await open('Transactions');
    await app.user.click(await screen.findByRole('button', { name: 'November' }));
    const month = () => dialog('Month');
    const field = () => within(month()).getByLabelText('From') as HTMLInputElement;
    await fireEvent.input(field(), { target: { value: '2026-06-01' } });
    await esc(field());
    expect(field().value).toBe('');
    expect(month()).toBeTruthy();
    await esc(field());
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  });

  it('puts Custom’s days back and stays', async () => {
    const app = await analysis({ device: android }, 390);
    await app.user.click(button('Period: 6 months. Change'));
    await app.user.click(within(dialog('Period')).getByRole('button', { name: 'Custom' }));
    await waitFor(() => expect(to().value).toBe('2026-11-30'));
    await fireEvent.input(to(), { target: { value: '2026-10-31' } });
    await esc(to());
    expect(to().value).toBe('2026-11-30');
    expect(tabs()).toBeTruthy();
  });
});
