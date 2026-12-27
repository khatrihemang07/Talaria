/** Settings as five pages and the modules, each setting in one place. */
import { screen, waitFor, within } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import { dialog, renderApp } from '../test/render';

type App = Awaited<ReturnType<typeof renderApp>>;
const settings = () => within(dialog('Settings'));
const listed = () =>
  [...dialog('Settings').querySelectorAll('[data-nav]')].map((b) =>
    b.textContent?.replace(/\s+/g, ' ').trim(),
  );
const open = async (app: App) => {
  await app.user.click(screen.getByRole('button', { name: 'Settings' }));
};
const page = (app: App, name: string | RegExp) =>
  app.user.click(settings().getByRole('button', { name }));
const rows = () =>
  [...dialog('Settings').querySelectorAll('.sbody [data-set]')].map((e) =>
    e.getAttribute('data-set'),
  );

describe('the list of settings', () => {
  it('has five pages and then the modules, those that are off marked', async () => {
    const app = await renderApp({ modules: ['mail', 'apply', 'money'], needsAi: true });
    await open(app);
    expect(listed()).toEqual([
      'General',
      'Appearance',
      'AI',
      'Devices',
      'Data',
      'Mail Off',
      'Auto Apply',
      'Transactions',
    ]);
  });

  it('keeps General, Appearance and Devices with no engine', async () => {
    const app = await renderApp({
      modules: [],
      device: { platform: 'android', role: 'none', canPair: false },
    });
    await open(app);
    expect(listed()).toEqual(['General', 'Appearance', 'Devices']);
  });

  it('keeps the version, data folder and removing data each in one place', async () => {
    const app = await renderApp();
    await open(app);
    expect(rows()).toEqual(['Version']);
    await page(app, 'Data');
    expect(rows()).toEqual(['Data folder', 'Remove Mail data', 'Remove Transactions data']);
    await page(app, 'Mail');
    await settings().findByRole('textbox', { name: 'Signature' });
    expect(settings().queryByRole('button', { name: /^Remove/ })).toBeNull();
  });

  it('says on Devices how the engine is, and what it lacks', async () => {
    const app = await renderApp({
      engine: {
        status: {
          state: 'missing',
          prerequisites: [{ id: 'browser', label: 'A browser', met: false }],
        },
      },
    });
    await open(app);
    await page(app, 'Devices');
    await waitFor(() =>
      expect(dialog('Settings').textContent).toContain(
        'The engine. This device. Not ready. Needs A browser.',
      ),
    );
  });
});

describe('Choose modules on Home', () => {
  const off = async (width: number) => {
    const app = await renderApp({ modules: ['mail', 'money'], off: true }, width);
    await app.user.click(screen.getByRole('button', { name: 'Choose modules' }));
    return app;
  };

  it("opens the first module's page", async () => {
    await off(1440);
    expect(settings().getByRole('heading', { level: 2, name: 'Mail' })).toBeTruthy();
    expect(settings().getByRole('switch', { name: 'Mail module' })).toBeTruthy();
  });

  it('opens the list on a phone', async () => {
    await off(390);
    expect(settings().getByRole('button', { name: 'Mail Off' })).toBeTruthy();
    expect(settings().queryByRole('switch')).toBeNull();
  });
});

describe('a settings row', () => {
  it('keeps the room for Saved before its control, so controls end in one line', async () => {
    const app = await renderApp();
    await open(app);
    await page(app, 'Appearance');
    const control = settings().getByRole('switch', { name: 'Show figures panel' });
    const row = control.closest('.set')!;
    expect(row.lastElementChild).toBe(control);
    expect(control.previousElementSibling?.classList.contains('saved')).toBe(true);
    await app.user.click(control);
    await waitFor(() => expect(row.querySelector('.saved')!.textContent).toBe('Saved'));
  });
});

describe("a module's prerequisites", () => {
  it('are said only when it has some', async () => {
    const app = await renderApp({ needsAi: true });
    await open(app);
    await page(app, 'Transactions');
    expect(dialog('Settings').textContent).not.toMatch(/prerequisites|Needs/i);
    await page(app, 'Mail Off');
    expect(settings().getByText('Needs an AI connection. Missing.')).toBeTruthy();
  });
});
