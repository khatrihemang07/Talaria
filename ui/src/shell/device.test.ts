/** This device is not the engine: a phone connected to a Mac still behaves as a phone. */
import { screen, within } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import { MAC, PHONE } from '../test/fake-engine';
import { dialog, places, renderApp } from '../test/render';

const openSettings = async (user: Awaited<ReturnType<typeof renderApp>>['user']) => {
  await user.click(within(places()).getByRole('button', { name: 'More' }));
  await user.click(screen.getByRole('menuitem', { name: 'Settings' }));
  return within(dialog('Settings'));
};

describe('a phone connected to a Mac', () => {
  it('has no shortcuts, key hints or sidebar command', async () => {
    const { user } = await renderApp({ device: PHONE, engine: { platform: 'macos' } }, 390);
    expect(document.querySelector('.kbd')).toBeNull();
    const panes = await openSettings(user);
    expect(panes.queryByRole('button', { name: 'Shortcuts' })).toBeNull();
    await user.click(panes.getByRole('button', { name: 'Close Settings' }));
    await user.click(screen.getByRole('button', { name: 'Search and commands' }));
    await user.type(screen.getByRole('combobox'), 'sidebar');
    expect(screen.queryByRole('option', { name: /sidebar/i })).toBeNull();
  });

  it('keeps the Mac’s own options, under the Mac’s name', async () => {
    const { user, engine } = await renderApp({ device: PHONE }, 390);
    const panes = await openSettings(user);
    await user.click(panes.getByRole('button', { name: 'General' }));
    expect(panes.getByRole('heading', { name: MAC })).toBeTruthy();
    await user.click(panes.getByRole('switch', { name: 'Menu bar icon' }));
    expect(engine.settings.menuBarIcon).toBe(true);
  });

  it('says the samples are the Mac’s Sandbox', async () => {
    await renderApp({ device: PHONE, engine: { sandbox: true } }, 390);
    expect(screen.getByText('Sample data from your Mac’s Sandbox')).toBeTruthy();
  });
});
