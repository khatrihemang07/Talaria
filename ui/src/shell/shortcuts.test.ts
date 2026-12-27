import { screen, within } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import { fakeEngine } from '../test/fake-engine';
import { dialog, renderApp } from '../test/render';

type User = Awaited<ReturnType<typeof renderApp>>['user'];
const empty = () => renderApp({}, 1440, fakeEngine({ modules: [] }), []);

const listed = () =>
  [...document.querySelectorAll('.keys span:first-child')].map((e) => e.textContent);
const openShortcuts = async (user: User) => {
  (document.activeElement as HTMLElement | null)?.blur();
  await user.keyboard('?');
};

describe('an app with no modules', () => {
  it('lists only the shortcuts that do something', async () => {
    const { user } = await empty();
    await openShortcuts(user);
    expect(listed()).toEqual([
      'Command menu',
      'Home',
      'Settings',
      'Close or go back',
      'Show or narrow the sidebar',
      'Show shortcuts',
    ]);
  });

  it('says the same in Settings, Shortcuts', async () => {
    const { user } = await empty();
    await user.click(screen.getByRole('button', { name: 'Settings' }));
    await user.click(within(dialog('Settings')).getByRole('button', { name: 'General' }));
    await user.click(within(dialog('Settings')).getByRole('button', { name: /^Shortcuts, / }));
    expect(listed()).toContain('Command menu');
    expect(listed()).not.toContain('Archive mail');
    expect(listed()).not.toContain('Undo');
  });

  it('has nothing of a module in the command menu, New or settings search', async () => {
    const { user } = await empty();
    expect(screen.queryByRole('button', { name: 'New' })).toBeNull();
    await user.keyboard('n');
    expect(screen.queryByRole('menu')).toBeNull();

    await user.keyboard('/');
    const options = () =>
      within(dialog('Command menu'))
        .queryAllByRole('option')
        .map((o) => o.textContent ?? '');
    expect(options().join()).not.toMatch(/mail|payment|role|resume|figures|Turn /i);
    await user.type(screen.getByRole('combobox'), 'data');
    expect(options().join()).not.toMatch(/Remove/);
    await user.keyboard('{Escape}');

    await user.click(screen.getByRole('button', { name: 'Settings' }));
    await user.type(screen.getByRole('searchbox'), 'remove');
    expect(screen.getByText('No settings match.')).toBeTruthy();
  });
});

describe("a module's shortcuts", () => {
  it('are listed while it is on', async () => {
    const { user } = await renderApp();
    await openShortcuts(user);
    expect(listed()).toEqual(expect.arrayContaining(['Archive mail', 'Choose a category', 'Undo']));
  });

  it('go when it is off', async () => {
    const { user } = await renderApp({ modules: ['money'] });
    await openShortcuts(user);
    expect(listed()).toContain('Choose a category');
    expect(listed()).not.toContain('Archive mail');
  });
});
