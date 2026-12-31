/** A phone opens on what it last saw, and takes the Mac's answer when it comes. */
import { cleanup, render, screen, waitFor, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { createClient } from '../lib/client/client';
import { mail } from '../modules/mail';
import { fakeEngine, PHONE } from '../test/fake-engine';
import { changes, mailInDialog, places, renderApp, waitingList } from '../test/render';
import App from './App.svelte';

type Engine = ReturnType<typeof fakeEngine>;

afterEach(() => vi.useRealTimers());

/** A phone that has been used once, and so has a copy of what it showed. */
async function used() {
  const engine = fakeEngine({ device: PHONE });
  const { user } = await renderApp({}, 390, engine, mailInDialog);
  await user.click(waitingList().getByRole('button', { name: /^Reply to Ada Vale/ }));
  await screen.findByText('Hello, this is Ada Vale.');
  await user.keyboard('{Escape}');
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  cleanup();
  return engine;
}

function open(engine: Engine) {
  window.innerWidth = 390;
  render(App, { client: createClient(engine.transport), registry: mailInDialog });
  return userEvent.setup();
}

const reply = () => screen.getByRole('button', { name: 'Reply: Lunch on Friday?' });
const away = () => screen.queryByText('Your Mac is not answering.');
const quiet = () => new Promise((r) => setTimeout(r, 30));

describe('a cold start of a phone', () => {
  it('shows the saved copy while the Mac is asked, unchangeable and not as away', async () => {
    const engine = await used();
    const release = engine.hold('engine_info');
    const user = open(engine);
    await waitFor(() => expect(reply().hasAttribute('disabled')).toBe(true));
    expect(away()).toBeNull();
    expect(screen.queryByText(/Changes are off/)).toBeNull();

    await user.click(reply());
    expect(changes(engine).length).toBe(0);

    release();
    await waitFor(() => expect(reply().hasAttribute('disabled')).toBe(false));
  });

  it('says the Mac is away once it does not answer', async () => {
    const engine = await used();
    engine.drop();
    open(engine);
    await waitFor(() => expect(away()).not.toBeNull());
    expect(reply().hasAttribute('disabled')).toBe(true);
  });

  it('keeps an open item, and where the page was, through the replacement', async () => {
    const engine = await used();
    // The start’s own reading, and the one that opening or going somewhere asks for.
    const holds = [engine.hold('engine_info'), engine.hold('engine_info')];
    const release = () => {
      for (const go of holds) go();
    };
    const user = open(engine);
    await waitFor(() => expect(reply()).toBeTruthy());
    const scroller = document.getElementById('scroll')!;
    scroller.scrollTop = 40;
    await user.click(waitingList().getByRole('button', { name: /^Reply to Ada Vale/ }));
    const item = await screen.findByRole('dialog', { name: 'Lunch on Friday?' });
    await within(item).findByText('Hello, this is Ada Vale.');
    const archive = () => within(item).getByRole('button', { name: 'Archive' });
    expect(archive().hasAttribute('disabled')).toBe(true);
    expect(within(item).queryByText(/Changes are off/)).toBeNull();

    release();
    await waitFor(() => expect(archive().hasAttribute('disabled')).toBe(false));
    expect(screen.getByRole('dialog', { name: 'Lunch on Friday?' })).toBe(item);
    expect(scroller.scrollTop).toBe(40);
  });

  it('shows a module nothing was saved of as loading, not as empty or away', async () => {
    const engine = await used();
    engine.forget('module_query');
    // The start’s own reading, and the one that opening or going somewhere asks for.
    const holds = [engine.hold('engine_info'), engine.hold('engine_info')];
    const release = () => {
      for (const go of holds) go();
    };
    const user = open(engine);
    await waitFor(() => expect(reply()).toBeTruthy());
    await user.click(within(places()).getByRole('button', { name: /^Transactions/ }));
    expect(await screen.findByRole('status', { name: 'Loading' })).toBeTruthy();
    expect(screen.queryByRole('heading', { name: /Nothing saved/ })).toBeNull();
    release();
    await waitFor(() => expect(screen.queryByRole('status', { name: 'Loading' })).toBeNull());
  });

  it('takes a copy read under another contract for none', async () => {
    const engine = await used();
    engine.savedUnder('home', 'older');
    const release = engine.hold('engine_info');
    open(engine);
    await quiet();
    expect(screen.queryByRole('region', { name: 'Waiting for you' })).toBeNull();
    release();
    await waitFor(() => expect(reply()).toBeTruthy());
  });

  it('can pull to read again while the first answer is still on its way', async () => {
    const engine = await used();
    engine.hold('engine_info');
    open(engine);
    await waitFor(() => expect(reply()).toBeTruthy());
    engine.changed();
    await waitFor(() => expect(reply().hasAttribute('disabled')).toBe(false));
  });
});

describe('a Mac that is slow to answer', () => {
  const checking = () => screen.queryByText('Checking with your Mac.');
  const slow = () => waitFor(() => expect(checking()).not.toBeNull(), { timeout: 2500 });
  const words = (el: Element) => el.textContent?.replace(/\s+/g, ' ').trim();

  it('is not spoken of at once, then is, with the age of what is shown', async () => {
    const engine = await used();
    vi.useFakeTimers({ toFake: ['Date'] });
    vi.setSystemTime(Date.now() + 12 * 60_000);
    const release = engine.hold('engine_info');
    open(engine);
    await waitFor(() => expect(reply()).toBeTruthy());
    await new Promise((r) => setTimeout(r, 800));
    expect(checking()).toBeNull();
    await slow();
    expect(words(checking()!.closest('.banner')!)).toBe(
      'Checking with your Mac. Showing what was here 12 min ago. Changes are off until it answers.',
    );
    release();
    await waitFor(() => expect(checking()).toBeNull());
  });

  it('gives its reason where a control is off', async () => {
    const engine = await used();
    const holds = [engine.hold('engine_info'), engine.hold('engine_info')];
    const user = open(engine);
    await waitFor(() => expect(reply()).toBeTruthy());
    await user.click(waitingList().getByRole('button', { name: /^Reply to Ada Vale/ }));
    const item = await screen.findByRole('dialog', { name: 'Lunch on Friday?' });
    expect(within(item).queryByText(/Changes are off/)).toBeNull();
    expect(
      await within(item).findByText(
        'Changes are off until your Mac answers.',
        {},
        { timeout: 2500 },
      ),
    ).toBeTruthy();
    for (const release of holds) release();
    await waitFor(() => expect(within(item).queryByText(/Changes are off/)).toBeNull());
  });

  it('gives way to the Mac being away', async () => {
    const engine = await used();
    const release = engine.hold('engine_info');
    open(engine);
    await slow();
    engine.drop();
    release();
    await waitFor(() => expect(away()).not.toBeNull());
    expect(checking()).toBeNull();
  });
});

describe('Mail’s drafts', () => {
  /** What a Mac with no account connected answers. */
  const gone = () => {
    const engine = fakeEngine();
    engine.mail.act('disconnect', null);
    return (name: string, input: unknown = null) =>
      engine.transport.send('module_query', { module: 'mail', name, input });
  };

  it('are never cleared on the word of a saved copy', async () => {
    localStorage.setItem('talaria.drafts', '{"mail:new:body":"Half written"}');
    await mail.load(gone(), { filter: '', pages: 1, saved: true });
    expect(localStorage.getItem('talaria.drafts')).not.toBeNull();
    await mail.load(gone(), { filter: '', pages: 1 });
    expect(localStorage.getItem('talaria.drafts')).toBeNull();
  });
});
