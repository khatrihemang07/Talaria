/** The last browser check's findings, each held down. */
import { fireEvent, screen, waitFor, within } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { FakeOptions } from '../../test/fake-engine';
import { dialog, places, renderApp } from '../../test/render';

type App = Awaited<ReturnType<typeof renderApp>>;
const android = { platform: 'android' as const };
const region = (name: string | RegExp) => screen.getByRole('region', { name });
const text = (el: Element) => el.textContent?.replace(/\s+/g, ' ') ?? '';
const button = (name: string | RegExp) => screen.getByRole('button', { name });
const said = (span: string) => waitFor(() => expect(screen.getByText(span)).toBeTruthy());
const period = () => within(screen.getByRole('radiogroup', { name: 'Period' }));

async function open(options: FakeOptions = {}, width = 1440): Promise<App> {
  const app = await renderApp({ modules: ['money'], money: {}, ...options }, width);
  await app.user.click(within(places()).getByRole('button', { name: /^Transactions/ }));
  await waitFor(() => expect(region('The whole period')).toBeTruthy());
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
  for (const [name, value] of [
    ['From', first],
    ['To', last],
  ] as const) {
    const field = await screen.findByRole('textbox', { name });
    await app.user.clear(field);
    await app.user.type(field, `${value}{Enter}`);
  }
}
const headline = () => text(document.querySelector('.tx-trend .said')!);
afterEach(() => vi.restoreAllMocks());

describe('the balance headline', () => {
  it('says how far the bank statements go, as the figure above it does', async () => {
    const app = await open({ money: { late: true } });
    await balance(app);
    // Northway Bank's statements stop on the 17th: behind, so nothing is missing from the amount.
    expect(headline()).toMatch(/ on 26 December, statements up to 17 December, /);
    expect(headline()).not.toContain('incomplete');
    const figure = screen.getByRole('button', { name: /^Net balance, about ₹/ });
    expect(text(figure)).toContain('on 26 December, statements up to 17 December');
    expect(text(figure)).not.toContain('incomplete');
  });

  it('says it where the first is, as the difference is then not to be trusted', async () => {
    const app = await open();
    await balance(app);
    // Northway Bank's statements begin in January.
    await ownDays(app, 'oct 2025', 'mar 2026');
    await said('1 October 2025 to 31 March 2026');
    await waitFor(() => expect(headline()).toMatch(/than on 30 September 2025, incomplete\.$/));
  });
});

describe('an account with nothing known', () => {
  it('is as high as the chart it takes the place of', async () => {
    vi.spyOn(HTMLElement.prototype, 'clientHeight', 'get').mockImplementation(function (
      this: HTMLElement,
    ) {
      return this.classList.contains('tx-course') ? 517 : 0;
    });
    const app = await open();
    await balance(app);
    await ownDays(app, 'aug 2025', 'oct 2025');
    await said('1 August 2025 to 31 October 2025');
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
    ['a day’s payments', false, /^See payments on /],
    ['a day in Accounts', true, /^Open Accounts on /],
  ])('has the reading and its button again from %s', async (_, sided, opens) => {
    const app = await open({ device: android }, 390);
    if (sided) await balance(app);
    await read();
    const value = screen.getByRole('slider').getAttribute('aria-valuetext');
    await app.user.click(button(opens));
    await waitFor(() =>
      expect(screen.queryByRole('region', { name: 'The whole period' })).toBeNull(),
    );
    window.talaria?.handleBack();
    await waitFor(() => expect(document.activeElement).toBe(button(opens)));
    expect(screen.getByRole('slider').getAttribute('aria-valuetext')).toBe(value);
    expect(document.querySelector('.tx-plot .vguide')).toBeTruthy();
  });
});

describe('Escape in a date field', () => {
  const tabs = () => screen.queryByRole('radiogroup', { name: 'Transactions' });

  it('puts the day of Accounts back and stays, and only then goes back', async () => {
    const app = await open({ device: android }, 390);
    await app.user.click(within(tabs()!).getByRole('radio', { name: 'Accounts' }));
    const day = () => screen.getByLabelText('Day') as HTMLInputElement;
    await waitFor(() => expect(day().value).not.toBe(''));
    const was = day().value;
    const esc = () => fireEvent.keyDown(day(), { key: 'Escape' });
    day().focus();
    await fireEvent.keyDown(day(), { key: '1' });
    day().value = '2026-06-01';
    await esc();
    expect(day().value).toBe(was);
    expect(tabs()).toBeTruthy();
    await esc();
    await waitFor(() => expect(tabs()).toBeNull());
  });
});
