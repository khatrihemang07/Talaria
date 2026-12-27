import { screen, waitFor, within } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import { type FakeOptions, fakeEngine } from '../test/fake-engine';
import { dialog, mailInDialog, places, renderApp as renderReal } from '../test/render';

/** Mail's items are the dialog's sample here. */
const renderApp = (options: FakeOptions = {}, width = 1440, engine = fakeEngine(options)) =>
  renderReal(options, width, engine, mailInDialog);

const search = () => screen.getByRole('button', { name: 'Search and commands' });
const field = () => screen.getByRole('combobox') as HTMLInputElement;
const options = () => within(dialog('Command menu')).getAllByRole('option');
const text = (el: Element | undefined) => el?.textContent?.replace(/\s+/g, ' ').trim();
const gone = () => waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());

async function openSearch(width = 390) {
  const app = await renderApp({}, width);
  await app.user.click(search());
  return app;
}

describe('search on a phone', () => {
  it('goes back one step with Back, and closes from the first', async () => {
    const { user } = await openSearch();
    await user.click(options().find((o) => /Change landscape light/.test(o.textContent ?? ''))!);
    expect(screen.getByRole('button', { name: 'Back one step' })).toBeTruthy();
    window.talaria?.handleBack();
    expect(await screen.findByRole('button', { name: 'Close search' })).toBeTruthy();
    window.talaria?.handleBack();
    await gone();
  });

  it('asks for a search keyboard and shows what is waiting first, then New', async () => {
    await openSearch();
    expect(field().placeholder).toBe('Search Talaria');
    expect(field().getAttribute('enterkeyhint')).toBe('search');
    expect(document.activeElement).toBe(field());
    const sections = [...dialog().querySelectorAll('.csec')].map(text);
    expect(sections.slice(0, 3)).toEqual(['Waiting for you', 'New', 'Go to']);
    expect(text(options()[0])).toContain('Reply to Ada Vale');
    expect(options()[0]?.querySelector('.tile.mail')).not.toBeNull();
    expect(options()[0]?.getAttribute('aria-selected')).toBe('true');
  });

  it('runs the first result with Enter', async () => {
    const { user } = await openSearch();
    await user.keyboard('{Enter}');
    await waitFor(() =>
      expect(within(dialog()).getByRole('heading', { level: 2 }).textContent).toBe(
        'Lunch on Friday?',
      ),
    );
  });

  it('offers to clear only when there is text, and stops listing waiting items then', async () => {
    const { user } = await openSearch();
    expect(screen.queryByRole('button', { name: 'Clear search' })).toBeNull();
    await user.type(field(), 'walk');
    expect(within(dialog()).queryByText('Waiting for you')).toBeNull();
    await user.click(screen.getByRole('button', { name: 'Clear search' }));
    expect(field().value).toBe('');
    expect(document.activeElement).toBe(field());
  });

  it('closes by its arrow, or goes back one step inside a choice', async () => {
    const { user } = await openSearch();
    await user.type(field(), 'change theme');
    await user.keyboard('{Enter}');
    await user.click(screen.getByRole('button', { name: 'Back one step' }));
    await user.click(screen.getByRole('button', { name: 'Close search' }));
    await gone();
    expect(document.activeElement).toBe(search());
  });

  it('puts the keyboard away when the results are scrolled, not when a tap wobbles', async () => {
    await openSearch();
    const list = screen.getByRole('listbox');
    const touch = (type: string, clientY: number) => {
      const event = new Event(type, { bubbles: true });
      Object.defineProperty(event, 'touches', { value: [{ clientY }] });
      list.dispatchEvent(event);
    };
    touch('touchstart', 400);
    touch('touchmove', 397);
    expect(document.activeElement).toBe(field());
    touch('touchmove', 340);
    expect(document.activeElement).not.toBe(field());
  });

  it('is unchanged on a wider screen', async () => {
    await openSearch(1440);
    expect(field().placeholder).toBe('Search or run a command');
    expect(field().hasAttribute('enterkeyhint')).toBe(false);
    expect(within(dialog()).queryByRole('button', { name: 'Close search' })).toBeNull();
    expect(within(dialog()).queryByText('Waiting for you')).toBeNull();
  });
});

describe('Settings on a phone', () => {
  async function openSettings() {
    const app = await renderApp({}, 390);
    await app.user.click(within(places()).getByRole('button', { name: 'More' }));
    await app.user.click(screen.getByRole('menuitem', { name: 'Settings' }));
    return app;
  }
  const settings = () => within(dialog('Settings'));
  const onRow = (name: string) =>
    waitFor(() => expect(document.activeElement).toBe(settings().getByRole('button', { name })));

  it('has a back arrow and no Done, and moves the page behind', async () => {
    const { user } = await openSettings();
    expect(document.body.classList.contains('is-behind')).toBe(true);
    expect(settings().queryByRole('button', { name: 'Done' })).toBeNull();
    await user.click(settings().getByRole('button', { name: 'Close Settings' }));
    await gone();
    expect(document.body.classList.contains('is-behind')).toBe(false);
  });

  it('returns from a pane to the row it came from, by the arrow and by Back', async () => {
    const { user } = await openSettings();
    for (const back of [
      () => user.click(settings().getByRole('button', { name: 'Back to Settings' })),
      async () => void window.talaria?.handleBack(),
    ]) {
      await user.click(settings().getByRole('button', { name: 'Appearance' }));
      expect(settings().getByRole('heading', { name: 'Appearance' })).toBeTruthy();
      expect(settings().queryByRole('button', { name: 'Done' })).toBeNull();
      await back();
      await waitFor(() =>
        expect(settings().queryByRole('heading', { name: 'Appearance' })).toBeNull(),
      );
      await onRow('Appearance');
    }
  });

  it('keeps Tab inside an open pane, past what is hidden under it', async () => {
    const { user } = await openSettings();
    await user.click(settings().getByRole('button', { name: 'Mail' }));
    const last = await settings().findByRole('radio', { name: 'Neutral' });
    last.focus();
    await user.tab();
    expect(document.activeElement).toBe(
      settings().getByRole('button', { name: 'Back to Settings' }),
    );
  });

  it('gives focus to the current place when what opened it has gone', async () => {
    const { user } = await openSettings();
    window.innerWidth = 844;
    window.dispatchEvent(new Event('resize'));
    await user.click(await screen.findByRole('button', { name: 'Done' }));
    await gone();
    expect(document.activeElement?.getAttribute('aria-current')).toBe('page');
  });

  it('keeps Done on a wider screen', async () => {
    const { user } = await renderApp({}, 900);
    await user.click(screen.getByRole('button', { name: 'Settings' }));
    expect(settings().getByRole('button', { name: 'Done' })).toBeTruthy();
    expect(document.body.classList.contains('is-behind')).toBe(false);
  });
});

describe('a form on a phone', () => {
  it('names the keyboard each field needs', async () => {
    const { user } = await openSearch();
    await user.type(field(), 'write a mail');
    await user.keyboard('{Enter}');
    const to = await screen.findByRole('textbox', { name: 'To' });
    // Several addresses, so the keyboard for them without the rule for one.
    expect([to.getAttribute('inputmode'), to.getAttribute('autocapitalize')]).toEqual([
      'email',
      'off',
    ]);
    expect(to.getAttribute('enterkeyhint')).toBe('next');
    await user.type(screen.getByRole('textbox', { name: 'Subject' }), 'Hello{Enter}');
    expect(document.activeElement).toBe(screen.getByRole('textbox', { name: 'Message' }));
  });
});
