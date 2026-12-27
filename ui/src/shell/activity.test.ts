/** Activity: the newest on Home, and the whole record on its own page. */
import { screen, waitFor, within } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import type { ActivityEntry } from '../lib/client/bindings';
import type { FakeOptions } from '../test/fake-engine';
import { places, renderApp, settle } from '../test/render';

const log: Partial<ActivityEntry>[] = [
  {
    title: 'Reply sent',
    detail: 'Ada Vale',
    at: '2026-12-26T10:12',
    item: { module: 'mail', id: 'm1' },
    undo: { module: 'mail', token: 't1' },
  },
  { title: 'Archived', detail: 'Newsletter', at: '2026-12-26T09:00', count: 3 },
  {
    title: 'Payment filed',
    detail: 'Corner Shop',
    module: 'money',
    at: '2026-12-25T18:05',
    state: 'failed',
    device: 'Sam’s phone',
    here: false,
  },
  { title: 'Mail sent', detail: 'Ben Orr', at: '2026-12-25T08:00', state: 'unconfirmed' },
  {
    title: 'Theme changed',
    detail: 'Appearance',
    module: null,
    at: '2026-12-24T12:00',
    undoneAt: '2026-12-24T12:05',
  },
  { title: 'Device paired', detail: 'Sam’s iPad', module: null, at: '2026-12-24T11:00' },
];

const headings = () => screen.getAllByRole('heading', { level: 2 }).map((h) => h.textContent);
const titles = () => [...document.querySelectorAll('[data-entry] .ti')].map((t) => t.textContent);
const line = (title: string) =>
  [...document.querySelectorAll('[data-entry]')]
    .find((r) => r.querySelector('.ti')?.textContent === title)
    ?.textContent?.replace(/\s+/g, ' ')
    .trim();

async function page(options: FakeOptions = {}, width = 1440) {
  const app = await renderApp({ activity: log, ...options }, width);
  await app.user.click(screen.getByRole('button', { name: 'Show all activity' }));
  await screen.findByRole('heading', { level: 1, name: 'Activity' });
  await waitFor(() => expect(titles().length).toBeGreaterThan(0));
  return app;
}

describe('Home', () => {
  it('shows the newest five entries, in words, with a way to all of it', async () => {
    await renderApp({ activity: log });
    expect(titles()).toEqual([
      'Reply sent',
      'Archived',
      'Payment filed',
      'Mail sent',
      'Theme changed',
    ]);
    expect(line('Payment filed')).toContain('Failed · Corner Shop · from Sam’s phone');
    expect(line('Payment filed')).toContain('Yesterday');
    expect(line('Archived')).toContain('Newsletter · 3 times');
    expect(screen.getByRole('button', { name: 'Show all activity' })).toBeTruthy();
  });
});

describe('the Activity page', () => {
  it('is a place off the sidebar, grouped by day, and Back returns where it was opened', async () => {
    const app = await page();
    expect(within(places()).queryByRole('button', { name: /Activity/ })).toBeNull();
    expect(within(places()).queryByRole('button', { current: 'page' })).toBeNull();
    expect(headings()).toEqual(['Today', 'Yesterday']);
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Back to Home' }));
    await app.user.click(screen.getByRole('button', { name: 'Back to Home' }));
    await waitFor(() =>
      expect(document.activeElement).toBe(
        screen.getByRole('button', { name: 'Show all activity' }),
      ),
    );
  });

  it('loads more on asking', async () => {
    const app = await page();
    expect(titles()).toEqual(['Reply sent', 'Archived', 'Payment filed']);
    await app.user.click(screen.getByRole('button', { name: 'Load more' }));
    await waitFor(() => expect(titles()).toHaveLength(6));
    expect(headings()).toEqual(['Today', 'Yesterday', 'Thursday 24 December']);
    expect(line('Mail sent')).toContain('Not confirmed · Ben Orr');
    expect(line('Theme changed')).toContain('Undone at 12:05 · Appearance');
    expect(line('Reply sent')).not.toContain('Sam’s');
    expect(screen.queryByRole('button', { name: 'Load more' })).toBeNull();
  });

  it('filters by module and device, and searches', async () => {
    const app = await page();
    const module = screen.getByRole('combobox', { name: 'Module' });
    const device = screen.getByRole('combobox', { name: 'Device' });
    await app.user.selectOptions(module, 'Transactions');
    await waitFor(() => expect(titles()).toEqual(['Payment filed']));
    await app.user.selectOptions(module, 'All modules');
    await app.user.selectOptions(device, 'Sam’s phone');
    await waitFor(() => expect(titles()).toEqual(['Payment filed']));
    await app.user.selectOptions(device, 'All devices');
    const search = screen.getByRole('searchbox', { name: 'Search activity' });
    await app.user.type(search, 'ben mail');
    await waitFor(() => expect(titles()).toEqual(['Mail sent']));
    await app.user.type(search, 'zzz');
    await screen.findByRole('heading', { name: 'Nothing matches' });
    await app.user.click(screen.getByRole('button', { name: 'Clear filters' }));
    await waitFor(() => expect(titles()).toHaveLength(3));
  });

  it('undoes what can be undone and says when', async () => {
    const app = await page();
    await app.user.click(screen.getByRole('button', { name: 'Undo: Reply sent, Ada Vale' }));
    await waitFor(() => expect(line('Reply sent')).toContain('Undone at 10:24'));
    expect(screen.queryByRole('button', { name: /^Undo: Reply sent/ })).toBeNull();
  });

  it('reads a row that opens something as a plain button, with its whole line', async () => {
    await page();
    const row = screen.getByRole('button', { name: /Reply sent.*Ada Vale.*10:12/ });
    expect(row.hasAttribute('aria-haspopup')).toBe(false);
  });

  it('keeps focus on the row after Undo from the keyboard', async () => {
    const app = await page();
    const release = app.engine.hold('activity_page');
    screen.getByRole('button', { name: 'Undo: Reply sent, Ada Vale' }).focus();
    await app.user.keyboard('{Enter}');
    await settle();
    release();
    await waitFor(() => expect(line('Reply sent')).toContain('Undone at 10:24'));
    await settle();
    expect(document.activeElement).toBe(screen.getByRole('button', { name: /^Reply sent/ }));
  });

  it('gives the year of a day in another year', async () => {
    await page({ activity: [{ title: 'Old news', at: '2025-12-30T09:00' }] });
    expect(headings()).toEqual(['Tuesday 30 December 2025']);
  });

  it('opens an item', async () => {
    const app = await page();
    await app.user.click(screen.getByRole('button', { name: /^Reply sent/ }));
    const mail = await screen.findByRole('region', { name: 'Open mail' });
    expect(await within(mail).findByRole('heading', { name: 'Lunch on Friday?' })).toBeTruthy();
  });

  it('updates as things happen, keeping what was loaded', async () => {
    const app = await page();
    await app.user.click(screen.getByRole('button', { name: 'Load more' }));
    await waitFor(() => expect(titles()).toHaveLength(6));
    app.engine.log({ title: 'Payment added', at: '2026-12-26T10:19', module: 'money' });
    await waitFor(() => expect(titles()).toHaveLength(7));
    expect(titles()[0]).toBe('Payment added');
    expect(titles().at(-1)).toBe('Device paired');
  });

  it('is in the command menu, and Escape returns Home', async () => {
    const app = await renderApp({ activity: log });
    await settle();
    await app.user.keyboard('/activ');
    await app.user.keyboard('{Enter}');
    await screen.findByRole('heading', { level: 1, name: 'Activity' });
    await app.user.keyboard('{Escape}');
    await screen.findByRole('heading', { level: 1, name: /December/ });
  });

  it('says so when nothing has happened', async () => {
    const app = await renderApp();
    await app.user.keyboard('/activ');
    await app.user.keyboard('{Enter}');
    expect(await screen.findByRole('heading', { name: 'Nothing has happened yet' })).toBeTruthy();
  });
});

describe('a module that is off', () => {
  it('has no Undo on its rows, which it could only refuse', async () => {
    const entry = (title: string, module: string) => ({
      title,
      module,
      undo: { module, token: title },
    });
    const app = await renderApp({
      modules: ['mail', 'money'],
      activity: [entry('Statement counted', 'money'), entry('Reply sent', 'mail')],
    });
    expect(screen.getAllByRole('button', { name: /^Undo:/ })).toHaveLength(2);
    app.engine.modules.find((m) => m.id === 'money')!.status = { state: 'off' };
    app.engine.changed();
    await waitFor(() => expect(screen.getAllByRole('button', { name: /^Undo:/ })).toHaveLength(1));
    expect(screen.getByRole('button', { name: /^Undo: Reply sent/ })).toBeTruthy();
    expect(titles()).toContain('Statement counted');
  });
});
