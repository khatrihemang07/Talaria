/** Back to the list finds it where it was left, however far down. */
import { screen, waitFor, within } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { places, renderApp } from '../../test/render';

const region = (name: string) => screen.getByRole('region', { name });
const tab = (name: string) => screen.getByRole('radio', { name });
const day = (date: string) =>
  region('Transactions').querySelector<HTMLElement>(`[data-day="${date}"]`);

afterEach(() => vi.restoreAllMocks());

/**
 * The list scrolled down to `head`, as a page without layout cannot be: its box begins at 100,
 * and the day at its head `at` pixels down.
 */
function scrolled(head: string, at: () => number) {
  let top = 500;
  const set = vi.fn((to: number) => (top = to));
  vi.spyOn(Element.prototype, 'scrollTop', 'get').mockImplementation(() => top);
  vi.spyOn(Element.prototype, 'scrollTop', 'set').mockImplementation(set);
  vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(function (
    this: HTMLElement,
  ) {
    const date = this.dataset.day;
    if (!date)
      return { top: 100, bottom: this.matches('.tx-monthbar') ? 140 : 700, height: 40 } as DOMRect;
    if (date > head) return { top: -400, bottom: -200 } as DOMRect;
    return (
      date === head ? { top: at(), bottom: at() + 300 } : { top: 900, bottom: 950 }
    ) as DOMRect;
  });
  return set;
}

async function list() {
  const app = await renderApp({ modules: ['money'], money: { page: 20 } }, 1440);
  await app.user.click(within(places()).getByRole('button', { name: /^Transactions/ }));
  await waitFor(() =>
    expect(screen.getByRole('radiogroup', { name: 'Transactions' })).toBeTruthy(),
  );
  await app.user.click(tab('Transactions'));
  await waitFor(() => expect(region('Transactions').querySelector('[data-day]')).toBeTruthy());
  return app;
}
type App = Awaited<ReturnType<typeof list>>;
/** Older pages, until the list reaches a day of an older month. */
async function reach(app: App) {
  for (let n = 0; n < 3; n++) {
    const days = region('Transactions').querySelectorAll('[data-day]').length;
    await app.user.click(within(region('Transactions')).getByRole('button', { name: 'Show more' }));
    await waitFor(() =>
      expect(region('Transactions').querySelectorAll('[data-day]').length).toBeGreaterThan(days),
    );
  }
  const all = [...region('Transactions').querySelectorAll<HTMLElement>('[data-day]')];
  return all.at(-5)!.dataset.day!;
}

describe('Back to the list', () => {
  it.each([
    ['the account', () => screen.findByRole('button', { name: /^Harbour (Bank|Card), ending/ })],
    [
      'Net balance',
      async () =>
        within((await screen.findByText('Net balance that day')).parentElement!).getByRole(
          'button',
        ),
    ],
  ])('from a payment’s %s stands on the day it was left at', async (_, link) => {
    const app = await list();
    const head = await reach(app);
    const listed = () => region('Transactions').querySelectorAll('[data-day]').length;
    const read = listed();
    let at = 110;
    const set = scrolled(head, () => at);
    await app.user.click(day(head)!.querySelector<HTMLElement>('.tx-row .hit')!);
    await app.user.click(await link());
    await waitFor(() => expect(tab('Accounts').getAttribute('aria-checked')).toBe('true'));
    // Read again it begins with one page, and the day lies lower until it is scrolled to.
    at = 300;
    set.mockClear();
    window.talaria?.handleBack();
    await waitFor(() => expect(tab('Transactions').getAttribute('aria-checked')).toBe('true'));
    // As far as it had been read, so that there is as much under the day.
    await waitFor(() => expect(listed()).toBe(read));
    // 300 down now, 10 under the top of the box before: the list moves down by 190.
    await waitFor(() => expect(set.mock.lastCall![0]).toBe(set.mock.calls.at(-2)![0] + 190));
    // The keyboard is on the payment that was open, from where the arrows go on.
    const hits = () => [...region('Transactions').querySelectorAll('.tx-row .hit')];
    const left = () => day(head)!.querySelector('.tx-row .hit');
    await waitFor(() => expect(document.activeElement).toBe(left()));
    // Nothing later takes it elsewhere.
    await new Promise((r) => setTimeout(r, 50));
    expect(document.activeElement).toBe(left());
    const was = hits().indexOf(left()!);
    await app.user.keyboard('{ArrowDown}');
    expect(document.activeElement).toBe(hits()[was + 1]);
  });

  it('puts the keyboard back on the payment where the list was at its top', async () => {
    const app = await list();
    const rows = () => [...region('Transactions').querySelectorAll<HTMLElement>('.tx-row .hit')];
    const name = rows()[3]!.textContent;
    await app.user.click(rows()[3]!);
    await app.user.click(
      await screen.findByRole('button', { name: /^Harbour (Bank|Card), ending/ }),
    );
    await waitFor(() => expect(tab('Accounts').getAttribute('aria-checked')).toBe('true'));
    window.talaria?.handleBack();
    await waitFor(() => expect(tab('Transactions').getAttribute('aria-checked')).toBe('true'));
    await waitFor(() => expect(document.activeElement?.textContent).toBe(name));
    expect(rows().indexOf(document.activeElement as HTMLElement)).toBe(3);
  });
});
