// AI's guesses of shops' categories: marked, kept or changed with a press, and how the guessing
// stands.
import { cleanup, screen, waitFor, within } from '@testing-library/svelte';
import { afterEach, describe, expect, it } from 'vitest';
import type { FakeOptions } from '../../test/fake-engine';
import { dialog, places, renderApp } from '../../test/render';

afterEach(cleanup);

const GUESSES = { market: 'groceries', studio: 'shopping' };
const TROUBLE = 'No AI connection is set up.';

async function open(money: FakeOptions['money'] = { guesses: GUESSES }) {
  const app = await renderApp({ modules: ['money'], money }, 1440);
  await app.user.click(within(places()).getByRole('button', { name: /^Transactions/ }));
  await waitFor(() =>
    expect(screen.getByRole('radiogroup', { name: 'Transactions' })).toBeTruthy(),
  );
  return app;
}
type App = Awaited<ReturnType<typeof open>>;
const acts = (app: App) =>
  app.engine.calls
    .filter((c) => c.method === 'module_act' && (c.params as { name: string }).name === 'place')
    .map((c) => (c.params as { input: unknown }).input);
const list = async (app: App) => {
  await app.user.click(
    within(screen.getByRole('radiogroup', { name: 'Transactions' })).getByRole('radio', {
      name: 'Transactions',
    }),
  );
  await waitFor(() => expect(screen.getByRole('region', { name: 'Transactions' })).toBeTruthy());
  return screen.getByRole('region', { name: 'Transactions' });
};
const guessedPills = (within_: HTMLElement) =>
  within(within_).queryAllByRole('button', { name: /^Category: Groceries, AI's guess/ });
const sortLine = () => screen.findByRole('button', { name: /^Sort \d+ payees/ });
const sorter = async (app: App) => {
  await app.user.click(await sortLine());
  await waitFor(() => expect(dialog('Sort payees').querySelector('.tx-srow')).toBeTruthy());
  return dialog('Sort payees');
};

describe('a guessed category', () => {
  it('is marked on its rows, and kept from the payment with one press', async () => {
    const app = await open();
    const rows = await list(app);
    await waitFor(() => expect(guessedPills(rows).length).toBeGreaterThan(0));
    await app.user.click(within(rows).getAllByRole('button', { name: /^Corner Market/ })[0]!);
    const guess = await screen.findByRole('group', { name: "AI's guess" });
    await app.user.click(
      within(guess).getByRole('button', { name: 'Keep Groceries for Corner Market' }),
    );
    await waitFor(() => expect(guessedPills(rows)).toHaveLength(0));
    expect(acts(app)).toEqual([{ id: 'pmarket', category: 'groceries' }]);
    expect(screen.queryByRole('group', { name: "AI's guess" })).toBeNull();
  });

  it('is kept from the picker for everything paid to them, not one payment', async () => {
    const app = await open();
    const rows = await list(app);
    await waitFor(() => expect(guessedPills(rows).length).toBeGreaterThan(0));
    await app.user.click(guessedPills(rows)[0]!);
    const picker = await screen.findByRole('dialog', { name: 'Category for Corner Market' });
    await app.user.click(
      within(picker).getByRole('button', { name: "Keep Groceries, AI's guess" }),
    );
    await waitFor(() => expect(acts(app)).toEqual([{ id: 'pmarket', category: 'groceries' }]));
  });

  it('is said on the payee, and kept there', async () => {
    const app = await open({ guesses: { rent: 'home' } });
    const every = await screen.findByRole('region', { name: 'What repeats' });
    await app.user.click(within(every).getByRole('button', { name: /^Maple Residency/ }));
    const guess = await screen.findByRole('group', { name: "AI's guess" });
    await app.user.click(
      within(guess).getByRole('button', { name: 'Keep Home and bills for Maple Residency' }),
    );
    await waitFor(() => expect(screen.queryByRole('group', { name: "AI's guess" })).toBeNull());
    expect(acts(app)).toEqual([{ id: 'prent', category: 'home' }]);
  });

  const pill = () =>
    document.activeElement?.matches('button.tx-pill[aria-label^="Category:"]') ?? false;

  it('leaves the keyboard on the category once kept, on a payment and on a payee', async () => {
    const app = await open({ guesses: { market: 'groceries', rent: 'home' } });
    const every = await screen.findByRole('region', { name: 'What repeats' });
    await app.user.click(within(every).getByRole('button', { name: /^Maple Residency/ }));
    const keep = await screen.findByRole('button', { name: /^Keep .* for Maple Residency$/ });
    keep.focus();
    await app.user.keyboard('{Enter}');
    await waitFor(() => expect(screen.queryByRole('group', { name: "AI's guess" })).toBeNull());
    await waitFor(() => expect(pill()).toBe(true));
    cleanup();

    const again = await open();
    const rows = await list(again);
    await again.user.click(within(rows).getAllByRole('button', { name: /^Corner Market/ })[0]!);
    (await screen.findByRole('button', { name: 'Keep Groceries for Corner Market' })).focus();
    await again.user.keyboard('{Enter}');
    await waitFor(() => expect(screen.queryByRole('group', { name: "AI's guess" })).toBeNull());
    await waitFor(() => expect(pill()).toBe(true));
  });

  it('leaves the keyboard on the category once changed for all payments', async () => {
    const app = await open();
    const rows = await list(app);
    await app.user.click(within(rows).getAllByRole('button', { name: /^Corner Market/ })[0]!);
    await app.user.click(
      await screen.findByRole('button', { name: 'Change the category of Corner Market' }),
    );
    const picker = await screen.findByRole('dialog', { name: 'Category for Corner Market' });
    await app.user.click(within(picker).getAllByRole('button', { name: 'Eating out' })[0]!);
    await app.user.click(
      await within(picker).findByRole('button', { name: 'All payments to Corner Market' }),
    );
    await waitFor(() => expect(screen.queryByRole('group', { name: "AI's guess" })).toBeNull());
    await waitFor(() => expect(pill()).toBe(true));
  });

  it('of a large payee is confirmed in the sorting window', async () => {
    const app = await open();
    expect((await sortLine()).textContent).toContain('2 guessed by AI');
    const box = await sorter(app);
    const row = () =>
      within(
        [...box.querySelectorAll<HTMLElement>('.tx-srow')].find((r) =>
          r.textContent!.includes('Studio Ochre'),
        )!,
      );
    expect(row().getByText(/AI's guess/)).toBeTruthy();
    await app.user.click(row().getByRole('button', { name: 'Keep Shopping' }));
    await waitFor(() => expect(row().getByText(/^Placed in Shopping/)).toBeTruthy());
    expect(acts(app)).toEqual([{ id: 'pstudio', category: 'shopping' }]);
  });
});

const rowIn = (box: HTMLElement, name: string) =>
  [...box.querySelectorAll<HTMLElement>('.tx-srow')].find((r) => r.textContent!.includes(name))!;

describe('what AI only suggests', () => {
  it('is the first chip in the sorting window, said to be a suggestion, and placed with one press', async () => {
    const app = await open({ suggestions: { tea: 'shopping' } });
    const box = await sorter(app);
    const chips = within(
      within(rowIn(box, 'Lakshmi Tea Stall')).getByRole('group', { name: /^Place/ }),
    ).getAllByRole('button');
    expect(chips[0]!.textContent).toBe('AI suggests Shopping');
    expect(chips[0]!.className).toContain('suggested');
    expect(chips[0]!.className).not.toContain('guessed');
    // Three and More…, with no category twice.
    expect(chips).toHaveLength(4);
    expect(chips.filter((c) => c.textContent!.includes('Shopping'))).toHaveLength(1);
    await app.user.click(chips[0]!);
    await waitFor(() =>
      expect(within(rowIn(box, 'Lakshmi Tea Stall')).getByText(/^Placed in Shopping/)).toBeTruthy(),
    );
    expect(acts(app)).toEqual([{ id: 'ptea', category: 'shopping' }]);
  });
});

describe('a face in the sorting window', () => {
  it('has the icon the payee has elsewhere', async () => {
    const app = await open();
    const icon = (e: Element) => e.querySelector('.tx-face')!.innerHTML;
    const listed = await list(app);
    const elsewhere = icon(
      within(listed).getAllByRole('button', { name: /^Corner Market/ })[0]!.closest('.tx-row') ??
        within(listed).getAllByRole('button', { name: /^Corner Market/ })[0]!,
    );
    await app.user.click(
      within(screen.getByRole('radiogroup', { name: 'Transactions' })).getByRole('radio', {
        name: 'Analysis',
      }),
    );
    expect(icon(rowIn(await sorter(app), 'Corner Market'))).toBe(elsewhere);
  });
});

describe('how the guessing stands', () => {
  it('is said in the sorting window while AI is asked', async () => {
    const app = await open({ guessing: { on: true, asking: true } });
    expect((await sortLine()).textContent).toContain('AI is guessing');
    expect((await sorter(app)).textContent).toContain('AI is guessing what some shops sell.');
  });

  it('says why there are no guesses', async () => {
    const app = await open({ guessing: { on: true, trouble: TROUBLE } });
    expect((await sorter(app)).textContent).toContain(`AI cannot guess categories now. ${TROUBLE}`);
  });

  it('is on the settings page, with the way to the AI page', async () => {
    const app = await open({ guessing: { on: true, trouble: TROUBLE } });
    await sortLine();
    await app.user.click(screen.getByRole('button', { name: 'Statements and categories' }));
    const settings = await screen.findByRole('dialog', { name: 'Settings' });
    expect(
      await within(settings).findByRole('switch', { name: 'Guess categories with AI' }),
    ).toBeTruthy();
    expect(await within(settings).findByText(TROUBLE)).toBeTruthy();
    expect(within(settings).getByRole('button', { name: 'AI settings' })).toBeTruthy();
  });
});
