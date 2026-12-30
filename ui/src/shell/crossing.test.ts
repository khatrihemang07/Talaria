/** Readings that cross each other: what is open, and what has not been read. */
import { screen, waitFor, within } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import { createClient } from '../lib/client/client';
import { registry } from '../modules';
import type { MailConversation } from '../modules/mail/types';
import { fakeEngine } from '../test/fake-engine';
import { mailThread } from '../test/fake-mail';
import { places, renderApp } from '../test/render';
import { App } from './store.svelte';

const later = (ms = 30) => new Promise((r) => setTimeout(r, ms));
type Engine = ReturnType<typeof fakeEngine>;

describe('a change that arrives while a view is read', () => {
  it('still reads the open item again', async () => {
    const threads = [mailThread('m1', 'Ada Vale', 'Lunch on Friday?')];
    const engine = fakeEngine({ mail: { threads } });
    const { user } = await renderApp({}, 1440, engine);
    await user.click(within(places()).getByRole('button', { name: /^Mail/ }));
    await user.click(await screen.findByRole('button', { name: 'Search' }));
    const field = await screen.findByRole('searchbox', { name: 'Search mail' });
    await user.type(field, 'Lunch');
    const found = await screen.findByRole('region', { name: 'Found' });
    await user.click(within(found).getByRole('button', { name: /Ada Vale/ }));
    await screen.findAllByText('Hello, this is Ada Vale.');
    await later(300);

    const held = engine.mail.query('conversation', { id: 'm1' }) as MailConversation;
    held.messages[0]!.text = 'Make it half past one.';
    const release = engine.hold('home');
    engine.changed(['mail']);
    await later();
    // The search moves on while that reading is out: a view of Mail is read by itself.
    await user.type(field, ' on');
    await later(300);
    release();
    await waitFor(() =>
      expect(screen.getAllByText('Make it half past one.').length).toBeGreaterThan(0),
    );
  });
});

describe('a view of a module not read yet, asked for while it is being read', () => {
  /** The first screen is up, and Mail and Transactions are being read. */
  async function reading() {
    const engine = fakeEngine();
    const release = engine.hold('module_query');
    const app = new App(createClient(engine.transport), registry);
    app.start();
    await waitFor(() => expect(app.pending('mail')).toBe(true));
    return { engine, app, release };
  }

  it.each([
    ['is refused', (engine: Engine) => engine.refuse('module_query', 'Not now.')],
    ['does not reach the engine', (engine: Engine) => engine.drop()],
  ])('ends in what can be said when it %s', async (_, fail) => {
    const { engine, app, release } = await reading();
    fail(engine);
    app.setView('mail', { place: 'unread' });
    await later();
    engine.recover();
    release();
    await later();
    expect(app.pending('mail')).toBe(false);
    expect('mail' in app.data || 'mail' in app.broken || app.unsaved('mail')).toBe(true);
  });
});
