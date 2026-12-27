/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { cleanup, screen, waitFor, within } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import type { CoreSettings } from '../lib/client/bindings';
import { dialog, renderApp } from '../test/render';
import { actionsBelow, chromeScale } from './fit';
import { paintRememberedTheme } from './theme';

type User = Awaited<ReturnType<typeof renderApp>>['user'];
const root = () => document.documentElement;
const size = () => root().getAttribute('data-text');

const appearance = async (user: User) => {
  await user.click(screen.getByRole('button', { name: 'Settings' }));
  await user.click(within(dialog('Settings')).getByRole('button', { name: 'Appearance' }));
  return within(dialog('Settings')).getByRole('radiogroup', { name: 'Text size' });
};

describe('the text size', () => {
  it('is chosen under the theme, saved, and survives a reload', async () => {
    const { user, engine } = await renderApp();
    const choice = await appearance(user);
    expect(
      within(choice)
        .getAllByRole('radio')
        .map((r) => r.textContent?.trim()),
    ).toEqual(['Small', 'Standard', 'Large', 'Extra large']);
    expect(size()).toBe('standard');

    await user.click(within(choice).getByRole('radio', { name: 'Extra large' }));
    await waitFor(() => expect(size()).toBe('extra_large'));
    expect(engine.settings.textSize).toBe('extra_large');
    // The bar labels stop growing at 1.15 times.
    expect(root().style.getPropertyValue('--chrome-scale')).toBe('1.15');

    cleanup();
    root().removeAttribute('data-text');
    paintRememberedTheme();
    expect(size()).toBe('extra_large');
    await renderApp({}, 1440, engine);
    expect(size()).toBe('extra_large');
  });

  it('steps through the four in order by arrow keys, however they are laid out', async () => {
    const { user } = await renderApp({}, 390);
    await user.click(screen.getByRole('button', { name: 'More' }));
    await user.click(screen.getByRole('menuitem', { name: 'Settings' }));
    await user.click(within(dialog('Settings')).getByRole('button', { name: 'Appearance' }));
    const choice = within(dialog('Settings')).getByRole('radiogroup', { name: 'Text size' });
    expect(choice.classList.contains('pairs')).toBe(true);
    within(choice).getByRole('radio', { name: 'Standard' }).focus();
    for (const next of ['Large', 'Extra large', 'Small']) {
      await user.keyboard('{ArrowRight}');
      expect(document.activeElement).toBe(within(choice).getByRole('radio', { name: next }));
    }
  });

  it.each([undefined, 'enormous'])('reads %s as standard', async (textSize) => {
    const { user } = await renderApp({
      settings: { textSize: textSize as CoreSettings['textSize'] },
    });
    expect(size()).toBe('standard');
    const choice = await appearance(user);
    expect(
      within(choice).getByRole('radio', { name: 'Standard' }).getAttribute('aria-checked'),
    ).toBe('true');
  });

  it('can be changed from the command menu', async () => {
    const { user } = await renderApp();
    await user.keyboard('/change text size{Enter}');
    await user.keyboard('large{Enter}');
    await waitFor(() => expect(size()).toBe('large'));
  });

  it("lets the Android app's fields follow the size", async () => {
    await renderApp({ device: { platform: 'android' } });
    expect(root().getAttribute('data-platform')).toBe('android');
    expect(readFileSync('src/lib/design/platform.css', 'utf8')).toMatch(
      /html\[data-platform="android"\] \{\s*--field-min: 12px;/,
    );
  });

  it("is the phone's own, changed while the Mac is away", async () => {
    const { user, engine } = await renderApp({
      device: { platform: 'android', role: 'companion', engineName: 'Example Mac' },
    });
    const choice = await appearance(user);
    engine.drop();
    await user.click(within(choice).getByRole('radio', { name: 'Large' }));
    await waitFor(() => expect(size()).toBe('large'));
    expect(document.querySelector('.toast')).toBeNull();
  });
});

describe('fitting a chosen text size', () => {
  it('keeps a 360px phone at Large as it was: buttons beside their words', () => {
    expect(actionsBelow(360, 1)).toBe(false);
    expect(actionsBelow(360, 1.1)).toBe(false);
    expect(actionsBelow(360, 1.3)).toBe(true);
  });

  // The system scales the CSS size again, so what reaches the screen is system x scale x 12px.
  it.each([
    [1, 0.93, 1],
    [1, 1.1, 1.1],
    [1, 1.2, 1.15],
    [1.3, 1, 1.15],
    [2, 0.93, 1.15],
  ])(
    'draws the bar labels at system %s and size %s no more than 1.15 times',
    (system, ts, drawn) => {
      expect(Math.max(1, system * chromeScale(system * ts, system))).toBeCloseTo(drawn);
    },
  );
});
