/** When the Mac does not answer, loses an answer or runs another version. */
import { cleanup, screen, waitFor, within } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { type FakeOptions, fakeEngine, PHONE } from '../test/fake-engine';
import {
  dialog,
  mailInDialog,
  mailRow,
  places,
  renderApp as renderReal,
  settle,
  waitingList,
} from '../test/render';
import { Toasts } from './toast-store.svelte';

/** Mail's items are the dialog's sample here. */
const renderApp = (options: FakeOptions = {}, width = 1440, engine = fakeEngine(options)) =>
  renderReal(options, width, engine, mailInDialog);

/** A Mac newer than any release of this interface, so that releasing changes no test. */
const NEWER = '99.0.0';

afterEach(() => vi.useRealTimers());

const banner = () => screen.getByText('Your Mac is not answering.').closest('.banner')!;
const text = (el: Element) => el.textContent?.replace(/\s+/g, ' ').trim();
const disabled = (name: RegExp | string) =>
  screen.getByRole('button', { name }).hasAttribute('disabled');
const phone = (options: FakeOptions = {}) => renderApp({ device: PHONE, ...options }, 390);
const go = (user: Awaited<ReturnType<typeof renderApp>>['user'], place: string) =>
  user.click(within(places()).getByRole('button', { name: new RegExp(`^${place}`) }));

/** Read one mail, then close it, so that the phone has a copy of it. */
async function seen({ user }: Awaited<ReturnType<typeof renderApp>>) {
  await user.click(waitingList().getByRole('button', { name: /^Reply to Ada Vale/ }));
  await screen.findByText('Hello, this is Ada Vale.');
  await user.keyboard('{Escape}');
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
}

describe('a Mac that stops answering', () => {
  it('says so, with Try again and Why, and turns changes off', async () => {
    const { user, engine } = await phone();
    engine.stop();
    await waitFor(() => expect(banner()).toBeTruthy());
    expect(text(banner())).toContain(
      'Your Mac is not answering. Showing what was here less than a minute ago. Changes are off.',
    );
    expect(disabled('Reply: Lunch on Friday?')).toBe(true);

    await user.click(screen.getByRole('button', { name: 'Why?' }));
    const why = dialog('Your Mac is not answering');
    expect(text(why)).toContain('This device tried Wi-Fi and Tailscale.');
    expect(text(why)).toContain('Talaria is not open on the Mac.');
    await user.click(within(why).getByRole('button', { name: 'Close' }));

    engine.recover();
    await user.click(screen.getByRole('button', { name: 'Try again' }));
    expect(screen.getByText('Trying your Mac.')).toBeTruthy();
    await waitFor(() => expect(screen.queryByText('Your Mac is not answering.')).toBeNull());
  });

  it('still changes this device’s theme, and nothing else', async () => {
    const { user, engine } = await phone();
    engine.stop();
    await waitFor(() => expect(banner()).toBeTruthy());
    await user.click(within(places()).getByRole('button', { name: 'More' }));
    await user.click(screen.getByRole('menuitem', { name: 'Dark mode' }));
    await waitFor(() => expect(document.documentElement.getAttribute('data-theme')).toBe('dark'));
    await user.click(within(places()).getByRole('button', { name: 'More' }));
    await user.click(screen.getByRole('menuitem', { name: 'Settings' }));
    const panes = within(dialog('Settings'));
    await user.click(panes.getByRole('button', { name: 'Appearance' }));
    expect(panes.getByRole('radio', { name: 'Light' }).hasAttribute('disabled')).toBe(false);
    expect(panes.getByRole('radio', { name: 'Dusk' }).hasAttribute('disabled')).toBe(true);
  });

  it('turns off choosing a payment’s category', async () => {
    const { user, engine } = await phone();
    await go(user, 'Transactions');
    await user.click(screen.getByRole('radio', { name: 'Transactions' }));
    await user.click((await screen.findAllByRole('button', { name: /^Maple Residency/ }))[0]!);
    const chip = async () =>
      within(dialog('Maple Residency')).findByRole('button', { name: /^Category: Home and bills/ });
    expect((await chip()).hasAttribute('disabled')).toBe(false);
    engine.stop();
    const off = await chip();
    await waitFor(() => expect(off.hasAttribute('disabled')).toBe(true));
  });

  it('is heard as soon as the stream goes quiet', async () => {
    const { engine } = await phone();
    engine.silence();
    await waitFor(() => expect(banner()).toBeTruthy());
  });

  it('shows the saved copy on a cold start, with its age, and opens items from it', async () => {
    const engine = fakeEngine({ device: PHONE });
    await seen(await renderApp({}, 390, engine));
    cleanup();
    vi.useFakeTimers({ toFake: ['Date'] });
    vi.setSystemTime(Date.now() + 12 * 60_000);
    engine.drop();
    const { user } = await renderApp({}, 390, engine);
    expect(text(banner())).toContain('Showing what was here 12 min ago.');
    expect(waitingList().getAllByRole('button', { name: /^Reply to/ })).toHaveLength(3);
    await user.click(waitingList().getByRole('button', { name: /^Reply to Ada Vale/ }));
    const item = dialog('Lunch on Friday?');
    expect(text(item)).toContain('Hello, this is Ada Vale.');
    expect(within(item).getByRole('button', { name: 'Archive' }).hasAttribute('disabled')).toBe(
      true,
    );
    expect(text(item)).toContain('Changes are off until your Mac answers.');
  });

  it('says so for a mail that was never read', async () => {
    const engine = fakeEngine({ device: PHONE });
    await renderApp({}, 390, engine);
    cleanup();
    engine.drop();
    const { user } = await renderApp({}, 390, engine);
    await user.click(waitingList().getByRole('button', { name: /^Reply to Ada Vale/ }));
    await screen.findByText('That mail is not in the saved copy.');
  });

  it('does not call a module empty when nothing of it was saved', async () => {
    const engine = fakeEngine({ device: PHONE });
    await renderApp({}, 390, engine);
    cleanup();
    engine.forget('module_query');
    engine.drop();
    const { user } = await renderApp({}, 390, engine);
    await go(user, 'Mail');
    expect(screen.getByRole('heading', { name: 'Nothing saved for Mail' })).toBeTruthy();
    expect(screen.queryByText('Your inbox is empty')).toBeNull();
    expect(screen.queryByText('0 unread')).toBeNull();
  });

  it('speaks of the Mac and Tailscale to a browser with nothing to show', async () => {
    const engine = fakeEngine({ device: { ...PHONE, platform: 'web' } });
    engine.drop();
    await renderApp({}, 800, engine);
    expect(screen.getByRole('heading', { name: 'Your Mac is not answering' })).toBeTruthy();
    expect(
      screen.getByText(/awake, that Talaria is open on it and that Tailscale is on/),
    ).toBeTruthy();
    expect(document.body.textContent).not.toContain('on this network');
  });

  it('turns off editing Home’s figures', async () => {
    const { user, engine } = await renderApp({ device: PHONE }, 1440);
    engine.stop();
    await waitFor(() => expect(banner()).toBeTruthy());
    expect(disabled('Edit figures')).toBe(true);
    expect(disabled('Hide figures')).toBe(true);
    await user.click(screen.getByRole('button', { name: 'Settings' }));
    const panes = within(dialog('Settings'));
    await user.click(panes.getByRole('button', { name: 'Appearance' }));
    for (const control of [
      ...panes.getAllByRole('button', { name: /^Move / }),
      ...panes.getAllByRole('switch', { name: /^Show / }),
    ]) {
      expect(control.hasAttribute('disabled')).toBe(true);
    }
  });

  it('has nothing to show where nothing was saved', async () => {
    const engine = fakeEngine({ device: PHONE });
    engine.drop();
    await renderApp({}, 390, engine);
    expect(screen.getByRole('heading', { name: 'Your Mac is not answering' })).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Try again' })).toBeTruthy();
  });
});

describe('a change the Mac never had', () => {
  const NOTHING = 'Your Mac did not answer, so nothing was changed.';
  const busy = (el: Element) => el.getAttribute('aria-busy') === 'true';
  const later = { timeout: 2000 };

  it('keeps the button busy, then says so in the sheet and keeps what was typed', async () => {
    const { user, engine } = await phone();
    const release = engine.freeze();
    await user.click(waitingList().getByRole('button', { name: /^Reply to Ada Vale/ }));
    const item = () => dialog('Lunch on Friday?');
    await user.click(within(item()).getByRole('button', { name: 'Reply' }));
    await user.type(within(item()).getByRole('textbox'), 'Friday suits me');
    await settle();
    const send = within(item()).getByRole('button', { name: 'Send reply' });
    await user.click(send);
    expect(busy(send)).toBe(false);
    await waitFor(() => expect(busy(send)).toBe(true), later);

    release();
    await waitFor(() => expect(within(item()).getByText(NOTHING)).toBeTruthy());
    expect(busy(send)).toBe(false);
    expect((within(item()).getByRole('textbox') as HTMLTextAreaElement).value).toBe(
      'Friday suits me',
    );
  });

  it('keeps a row’s own button busy and says so', async () => {
    const { user, engine } = await phone({ quick: true });
    const release = engine.freeze();
    const act = screen.getByRole('button', { name: 'Reply: Lunch on Friday?' });
    await user.click(act);
    await waitFor(() => expect(busy(act)).toBe(true), later);
    release();
    await screen.findByText(NOTHING);
    expect(busy(act)).toBe(false);
  });

  it('marks nothing busy when the answer is quick', async () => {
    const { user } = await phone({ quick: true });
    const act = screen.getByRole('button', { name: 'Reply: Lunch on Friday?' });
    await user.click(act);
    await new Promise((r) => setTimeout(r, 1200));
    expect(document.querySelector('[aria-busy="true"]')).toBeNull();
  });
});

describe('a lost answer', () => {
  it('stays said for as long as asking again takes, however the message is touched', () => {
    vi.useFakeTimers();
    const toasts = new Toasts();
    toasts.show('Checking.', undefined, 35_000);
    // A finger resting on it, then leaving.
    toasts.pause();
    toasts.hold();
    vi.advanceTimersByTime(30_000);
    expect(toasts.current?.message).toBe('Checking.');
    vi.advanceTimersByTime(6000);
    expect(toasts.current).toBeNull();
  });

  it('is checked, and an unconfirmed change leaves the item where it is', async () => {
    const { user, engine } = await phone();
    engine.lose({
      code: 'unconfirmed',
      message: 'Your Mac did not confirm this. Check before trying again.',
    });
    await user.click(waitingList().getByRole('button', { name: /^Reply to Ada Vale/ }));
    await user.click(within(dialog('Lunch on Friday?')).getByRole('button', { name: 'Archive' }));
    expect(screen.getByText('The connection dropped. Checking with your Mac.')).toBeTruthy();
    await screen.findByText('Your Mac did not confirm this. Check before trying again.');
    expect(screen.queryByText('Your Mac is not answering.')).toBeNull();
    await settle();
    await user.keyboard('{Escape}');
    expect(waitingList().getByRole('button', { name: /^Reply to Ada Vale/ })).toBeTruthy();
  });
});

describe('another version on the Mac', () => {
  const newer = { engine: { version: NEWER } };

  it('shows a module’s saved copy read only, on its screen and on Home', async () => {
    const { user, engine } = await phone(newer);
    engine.modules.find((m) => m.id === 'mail')!.contract = 'other';
    engine.changed();
    await screen.findByText('Update Talaria on this phone to use Mail.');
    expect(disabled('Reply: Lunch on Friday?')).toBe(true);

    // Home's New offers only what still works, and Mail's own screen has no New at all.
    await user.click(screen.getByRole('button', { name: 'New' }));
    expect(screen.getByRole('menuitem', { name: 'Add statements' })).toBeTruthy();
    expect(screen.queryByRole('menuitem', { name: 'Write a mail' })).toBeNull();
    await user.keyboard('{Escape}');
    await settle();
    await go(user, 'Mail');
    expect(screen.getByText('Update Talaria on this phone to use Mail.')).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Write a mail' }).hasAttribute('disabled')).toBe(
      true,
    );
    await user.click(mailRow(/Ada Vale/));
    const item = await screen.findByRole('region', { name: 'Open mail' });
    expect(within(item).getByRole('button', { name: 'Archive' }).hasAttribute('disabled')).toBe(
      true,
    );
    expect(text(item)).toContain('Update Talaria on this phone to change this.');
  });

  it('shows no count or filters for a module it has nothing saved of', async () => {
    const { user } = await phone({ engine: { version: NEWER }, contracts: { mail: 'other' } });
    await go(user, 'Mail');
    expect(screen.queryByText('0 unread')).toBeNull();
    expect(screen.queryByRole('combobox', { name: 'Show' })).toBeNull();
  });

  it('keeps showing the last copy this phone could read, also after a restart away', async () => {
    const engine = fakeEngine({ device: PHONE, engine: { version: NEWER } });
    await seen(await renderApp({}, 390, engine));
    engine.modules.find((m) => m.id === 'mail')!.contract = 'newer';
    const before = engine.calls.length;
    engine.changed();
    await screen.findByText('Update Talaria on this phone to use Mail.');
    const asked = engine.calls
      .slice(before)
      .filter((c) => c.method === 'module_query')
      .map((c) => (c.params as { module: string }).module);
    expect(asked).not.toContain('mail');

    cleanup();
    engine.drop();
    const { user } = await renderApp({}, 390, engine);
    expect(screen.getByText('Update Talaria on this phone to use Mail.')).toBeTruthy();
    await go(user, 'Mail');
    await user.click(mailRow(/Ada Vale/));
    const item = await screen.findByRole('region', { name: 'Open mail' });
    await within(item).findByText('Hello, this is Ada Vale.');
    expect(text(item)).toContain('Hello, this is Ada Vale.');
    expect(within(item).getByRole('button', { name: 'Archive' }).hasAttribute('disabled')).toBe(
      true,
    );
  });

  it('shows nothing of a module’s copy read under a contract it does not speak', async () => {
    const engine = fakeEngine({ device: PHONE });
    await renderApp({}, 390, engine);
    cleanup();
    engine.savedUnder('module_query', 'older');
    engine.drop();
    const { user } = await renderApp({}, 390, engine);
    await go(user, 'Mail');
    expect(screen.getByRole('heading', { name: 'Nothing saved for Mail' })).toBeTruthy();
    expect(document.body.textContent).not.toContain('Ada Vale, Lunch');
  });

  it('shows nothing of a saved answer read under another core contract', async () => {
    const engine = fakeEngine({ device: PHONE });
    await renderApp({}, 390, engine);
    cleanup();
    engine.savedUnder('home', 'older');
    engine.drop();
    await renderApp({}, 390, engine);
    expect(screen.getByRole('heading', { name: 'Your Mac is not answering' })).toBeTruthy();
    expect(screen.queryByRole('region', { name: 'Waiting for you' })).toBeNull();
  });

  it.each([
    ['0.0.9', 'Update Talaria on your Mac to use Mail.'],
    [__VERSION__, 'The two versions of Talaria differ. Update the older one to use Mail.'],
  ])('says who to update when the Mac has %s', async (version, line) => {
    await phone({ engine: { version }, contracts: { mail: 'other' } });
    expect(screen.getByText(line)).toBeTruthy();
  });

  it('shows only the update message when the core differs', async () => {
    await phone({ engine: { version: NEWER, contract: 'other' } });
    expect(
      screen.getByRole('heading', {
        name: 'Update Talaria on this phone to use it with your Mac.',
      }),
    ).toBeTruthy();
    expect(screen.queryByRole('region', { name: 'Waiting for you' })).toBeNull();
    expect(within(places()).queryByRole('button', { name: /Mail/ })).toBeNull();
  });

  it('is not checked on the engine itself', async () => {
    await renderApp({ contracts: { mail: 'other' }, engine: { contract: 'other' } });
    expect(screen.queryByText(/Update Talaria/)).toBeNull();
    expect(waitingList().getAllByRole('button', { name: /^Reply to/ })).toHaveLength(3);
  });
});
