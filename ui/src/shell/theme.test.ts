import { cleanup, screen, waitFor, within } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { dialog, places, renderApp } from '../test/render';

const theme = () => document.documentElement.getAttribute('data-theme');
const darkDevice = () =>
  vi.stubGlobal('matchMedia', (query: string) => ({
    matches: query.includes('dark'),
    addEventListener() {},
    removeEventListener() {},
  }));

afterEach(() => vi.unstubAllGlobals());

describe('the quick theme switch', () => {
  it('switches at once, names the other mode, saves and survives a reload', async () => {
    const { user, engine } = await renderApp();
    await user.click(screen.getByRole('button', { name: 'Dark mode' }));

    expect(theme()).toBe('dark');
    expect(screen.getByRole('button', { name: 'Light mode' })).toBeTruthy();
    expect(engine.settings.theme).toBe('dark');

    cleanup();
    await renderApp({ engine: undefined }, 1440, engine);
    expect(theme()).toBe('dark');
    expect(screen.getByRole('button', { name: 'Light mode' })).toBeTruthy();
  });

  it('sits directly above Settings', async () => {
    await renderApp();
    const settings = screen.getByRole('button', { name: 'Settings' });
    expect(settings.previousElementSibling?.textContent?.trim()).toBe('Dark mode');
  });

  it('judges by what is showing when the setting follows a dark device', async () => {
    darkDevice();
    const { user, engine } = await renderApp({ settings: { theme: 'system' } });
    await user.click(screen.getByRole('button', { name: 'Light mode' }));
    expect(theme()).toBe('light');
    expect(engine.settings.theme).toBe('light');
  });

  it('is in More on a phone, above Settings', async () => {
    const { user } = await renderApp({}, 390);
    await user.click(within(places()).getByRole('button', { name: 'More' }));
    const items = within(dialog('More'))
      .getAllByRole('menuitem')
      .map((i) => i.textContent?.trim());
    expect(items).toEqual(['Dark mode', 'Settings']);
    await user.click(within(dialog('More')).getByRole('menuitem', { name: 'Dark mode' }));
    await waitFor(() => expect(theme()).toBe('dark'));
  });

  it('is in the command menu', async () => {
    const { user } = await renderApp();
    await user.keyboard('/dark mode{Enter}');
    await waitFor(() => expect(theme()).toBe('dark'));
  });
});
