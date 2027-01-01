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

  it('answers a press at once, and fills in the item when its module is read', async () => {
    const { engine, release, user } = await slowModules();
    // Opening reads the item and everything again, and both are held too.
    const more = Array.from({ length: 8 }, () => engine.hold('module_query'));
    await user.click(screen.getAllByRole('button', { name: /^Reply to Ada Vale/ })[0]!);
    const item = screen.getByRole('dialog', { name: 'Reply to Ada Vale' });
    expect(within(item).getByText('Reading')).toBeTruthy();
    expect(within(item).queryByRole('button', { name: 'Archive' })).toBeNull();
    for (const go of [release, ...more]) go();
    expect(await screen.findByRole('dialog', { name: 'Lunch on Friday?' })).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Archive' })).toBeTruthy();
  });

  it('does not bring back an item that was closed while it was being read', async () => {
    const { release, user } = await slowModules();
    await user.click(screen.getAllByRole('button', { name: /^Reply to Ada Vale/ })[0]!);
    await user.keyboard('{Escape}');
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    release();
    await new Promise((r) => setTimeout(r, 60));
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it('opens a form from New at once, and puts the caret in it when it can be filled', async () => {
    window.innerWidth = 1440;
    const engine = fakeEngine({ modules: ['apply'] });
    const holds = [engine.hold('module_query'), engine.hold('module_query')];
    render(App, { client: createClient(engine.transport), registry });
    const user = userEvent.setup();
    await user.click(await screen.findByRole('button', { name: 'New' }));
    await user.click(screen.getByRole('menuitem', { name: 'Add links' }));
    expect(screen.getByRole('dialog', { name: 'Add links' })).toBeTruthy();
    for (const release of holds) release();
    const box = await screen.findByRole('textbox', { name: 'Links' });
    await waitFor(() => expect(document.activeElement).toBe(box));
  });

  it('forgets a mail asked for on Mail’s screen once another place is gone to', async () => {
    window.innerWidth = 1440;
    const engine = fakeEngine();
    const holds = [1, 2, 3, 4, 5, 6].map(() => engine.hold('module_query'));
    render(App, { client: createClient(engine.transport), registry });
    const user = userEvent.setup();
    const row = await screen.findAllByRole('button', { name: /^Reply to Ada Vale/ });
    await user.click(row[0]!);
    expect(place(/^Mail/).getAttribute('aria-current')).toBe('page');
    await user.click(place(/^Home/));
    for (const release of holds) release();
    await new Promise((r) => setTimeout(r, 60));
    await user.click(place(/^Mail/));
    await screen.findByRole('button', { name: 'Search' });
    await new Promise((r) => setTimeout(r, 60));
    expect(screen.queryByRole('region', { name: 'Open mail' })).toBeNull();
  });
});

describe('search while modules are still being read', () => {
  it('says so, rather than that nothing matches', async () => {
    const { release, user } = await slowModules();
    await user.click(screen.getByRole('button', { name: 'Search and commands' }));
    const menu = screen.getByRole('dialog', { name: 'Command menu' });
    await user.type(within(menu).getByRole('combobox'), 'zzzz');
    expect(within(menu).getByText('Still reading.')).toBeTruthy();
    expect(within(menu).queryByText(/Nothing matches/)).toBeNull();
    release();
    await waitFor(() => expect(within(menu).queryByText('Still reading.')).toBeNull());
    expect(within(menu).getByText('Nothing matches. Try fewer letters.')).toBeTruthy();
  });

  it('keeps saying so under what matches so far', async () => {
    const { release, user } = await slowModules();
    await user.click(screen.getByRole('button', { name: 'Search and commands' }));
    const menu = screen.getByRole('dialog', { name: 'Command menu' });
    await user.type(within(menu).getByRole('combobox'), 'settings');
    expect(within(menu).getAllByRole('option').length).toBeGreaterThan(0);
    expect(within(menu).getByText('Still reading.')).toBeTruthy();
    release();
  });
});

describe('the header of a module still being read', () => {
  /** Nothing from any module is ever answered. */
  async function unanswered(width: number) {
    window.innerWidth = width;
    const engine = fakeEngine();
    for (let n = 0; n < 8; n++) engine.hold('module_query');
    render(App, { client: createClient(engine.transport), registry });
    const user = userEvent.setup();
    await screen.findByRole('navigation', { name: 'Places' });
    return user;
  }

  it.each([1440, 390])('is Transactions’ own, places and all (%i wide)', async (width) => {
    const user = await unanswered(width);
    await user.click(place(/^Transactions/));
    expect(screen.getByRole('radio', { name: 'Analysis' })).toBeTruthy();
    expect(await screen.findByRole('status', { name: 'Loading' })).toBeTruthy();
  });

  it.each([1440, 390])('stands where Mail’s will, search and all (%i wide)', async (width) => {
    const user = await unanswered(width);
    await user.click(place(/^Mail/));
    expect(screen.getByRole('heading', { level: 2, name: 'Inbox' })).toBeTruthy();
    const search = screen.getByRole('button', { name: 'Search' }) as HTMLButtonElement;
    expect(search.disabled).toBe(true);
    expect(await screen.findByRole('status', { name: 'Loading' })).toBeTruthy();
    expect(document.querySelector('.fmail .f-list')).toBeTruthy();
  });
});
