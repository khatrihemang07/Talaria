import { render, screen, waitFor, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { createClient } from '../lib/client/client';
import { registry } from '../modules';
import { fakeEngine } from '../test/fake-engine';
import { mailInDialog } from '../test/render';
import App from './App.svelte';

const launch = () => {
  window.innerWidth = 390;
  const engine = fakeEngine();
  const shown = vi.fn();
  const release = engine.hold('modules_list');
  render(App, { client: createClient({ ...engine.transport, shown }), registry });
  return { shown, release };
};
const tabs = () => screen.queryByRole('navigation', { name: 'Places' });

describe('launch', () => {
  it('draws and announces nothing until the module list is in', async () => {
    const { shown, release } = launch();
    await new Promise((r) => setTimeout(r, 100));
    expect(shown).not.toHaveBeenCalled();
    expect(tabs()).toBeNull();

    release();
    await waitFor(() => expect(shown).toHaveBeenCalled());
    expect(screen.getByRole('button', { name: 'Mail' })).toBeTruthy();
  });

  it('gives up waiting after a second', async () => {
    const { shown } = launch();
    await waitFor(() => expect(shown).toHaveBeenCalled(), { timeout: 2000 });
    expect(tabs()).not.toBeNull();
  });
});

/** A Mac whose first answer from any module is held until released. */
async function slowModules(width = 1440) {
  window.innerWidth = width;
  const engine = fakeEngine();
  const shown = vi.fn();
  const release = engine.hold('module_query');
  render(App, {
    client: createClient({ ...engine.transport, shown }),
    registry: mailInDialog,
  });
  await waitFor(() => expect(shown).toHaveBeenCalled(), { timeout: 800 });
  return { engine, release, user: userEvent.setup() };
}
const place = (name: RegExp) =>
  within(screen.getByRole('navigation', { name: 'Places' })).getByRole('button', { name });

describe('the first screen', () => {
  it('is shown with Home before any module has answered', async () => {
    const { release } = await slowModules();
    expect(screen.getAllByRole('button', { name: /^Reply to Ada Vale/ }).length).toBeGreaterThan(0);
    release();
  });

  it('is followed at once by every other module, without being asked', async () => {
    const { engine, release } = await slowModules();
    release();
    await waitFor(() => {
      const read = engine.calls
        .filter((c) => c.method === 'module_query')
        .map((c) => (c.params as { module: string }).module);
      expect(new Set(read)).toEqual(new Set(['mail', 'money']));
    });
  });

  it('still reads the others when a change arrives before they are in', async () => {
    const { engine, release } = await slowModules();
    const from = engine.calls.length;
    engine.changed(['money']);
    await waitFor(() => {
      const read = engine.calls
        .slice(from)
        .filter((c) => c.method === 'module_query')
        .map((c) => (c.params as { module: string }).module);
      expect(new Set(read)).toEqual(new Set(['mail', 'money']));
    });
    release();
  });

  it('shows a module not yet read as loading, never as empty or broken', async () => {
    const { engine, release, user } = await slowModules();
    // Going there reads again, and that is held too.
    const again = engine.hold('module_query');
    await user.click(place(/^Mail/));
    expect(await screen.findByRole('status', { name: 'Loading' })).toBeTruthy();
    expect(document.body.textContent).not.toContain('inbox is empty');
    expect(screen.queryByRole('alert')).toBeNull();
    expect(screen.queryByText('0 unread')).toBeNull();
    again();
    release();
    await waitFor(() => expect(screen.queryByRole('status', { name: 'Loading' })).toBeNull());
  });

  it('opens an item asked for before its module was read, once it is', async () => {
    const { release, user } = await slowModules();
    await user.click(screen.getAllByRole('button', { name: /^Reply to Ada Vale/ })[0]!);
    expect(screen.queryByRole('dialog')).toBeNull();
    release();
    expect(await screen.findByRole('dialog', { name: 'Lunch on Friday?' })).toBeTruthy();
  });
});
