import { screen, waitFor, within } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import { type FakeOptions, fakeEngine } from '../test/fake-engine';
import {
  dialog,
  mailInDialog,
  places,
  renderApp as renderReal,
  settle,
  waitingList,
} from '../test/render';
import { actionsBelow, chromeScale } from './fit';

/** Mail's items are the dialog's sample here. */
const renderApp = (options: FakeOptions = {}, width = 1440, engine = fakeEngine(options)) =>
  renderReal(options, width, engine, mailInDialog);

type User = Awaited<ReturnType<typeof renderApp>>['user'];
const settingsPane = async (user: User, name: string) => {
  await user.click(screen.getByRole('button', { name: 'Settings' }));
  await user.click(within(dialog('Settings')).getByRole('button', { name }));
};

describe('a double press', () => {
  it('cannot close the sheet through the scrim that is now under the pointer', async () => {
    const { user } = await renderApp();
    await user.click(waitingList().getByRole('button', { name: /^Reply to Ada Vale/ }));
    await user.click(screen.getByRole('button', { name: 'Archive' }));
    await waitFor(() => expect(dialog().textContent).toContain('Draft contract'));
    await user.click(document.querySelector('.scrim')!);
    await user.click(screen.getByRole('button', { name: 'Close' }));
    expect(screen.getByRole('dialog')).toBeTruthy();

    await settle();
    await user.click(document.querySelector('.scrim')!);
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  });
});

describe('an engine that has gone quiet', () => {
  it('is said so on the next read, with the age of what is shown, and cleared on recovery', async () => {
    const { user, engine } = await renderApp();
    engine.drop();
    await user.click(within(places()).getByRole('button', { name: /^Mail/ }));
    const banner = await screen.findByText(/Showing what was last known/);
    expect(banner.closest('.banner')?.textContent).toContain('less than a minute ago');

    const fresh = screen.getByRole('button', { name: 'Write a mail' }) as HTMLButtonElement;
    expect(fresh.disabled).toBe(true);

    engine.recover();
    await waitFor(() => expect(screen.queryByText(/Showing what was last known/)).toBeNull(), {
      timeout: 7000,
    });
  }, 10000);

  it('is noticed on opening an item', async () => {
    const { user, engine } = await renderApp();
    engine.drop();
    await user.click(waitingList().getByRole('button', { name: /^Reply to Ada Vale/ }));
    await screen.findByText(/Showing what was last known/);
  });

  it("keeps a module's settings in view, disabled, with the reason", async () => {
    const { user, engine } = await renderApp();
    engine.drop();
    await settingsPane(user, 'Mail');
    await screen.findAllByText('Changes are off until the engine answers.');
    const field = (await screen.findByRole('textbox', { name: 'Signature' })) as HTMLInputElement;
    expect(field.readOnly).toBe(true);
    expect(
      (screen.getByRole('switch', { name: 'Mail module' }) as HTMLButtonElement).disabled,
    ).toBe(true);
  });
});

describe('a setting the engine refuses', () => {
  it('says why at the field, which keeps focus, and never says Saved', async () => {
    const { user } = await renderApp({ limit: true });
    await settingsPane(user, 'Transactions');
    const field = await screen.findByRole('textbox', { name: 'Monthly limit' });
    await user.clear(field);
    await user.type(field, 'abc');
    await user.tab();
    await waitFor(() => expect(field.getAttribute('aria-invalid')).toBe('true'));
    expect(within(dialog('Settings')).getByRole('alert').textContent).toBe(
      'Enter a limit above zero.',
    );
    expect(document.activeElement).toBe(field);
    expect(screen.queryByText('Saved')).toBeNull();
    expect(document.querySelector('.toast')).toBeNull();
  });
});

describe('letters typed with nothing focused', () => {
  it('open nothing; / opens the command menu', async () => {
    const { user } = await renderApp();
    (document.activeElement as HTMLElement | null)?.blur();
    await user.keyboard('qe');
    expect(screen.queryByRole('dialog')).toBeNull();
    await user.keyboard('/');
    expect(screen.getByRole('dialog', { name: 'Command menu' })).toBeTruthy();
  });
});

describe('as in the reference', () => {
  it('labels the unread figure on a phone as unread mail', async () => {
    await renderApp({}, 390);
    expect(screen.getByRole('button', { name: 'Mail: 3 unread mail' })).toBeTruthy();
  });

  it('shows the example sentence for the chosen tone', async () => {
    const { user } = await renderApp();
    await settingsPane(user, 'Mail');
    await screen.findByText(/I would be glad to talk/);
    await user.click(screen.getByRole('radio', { name: 'Brief' }));
    await waitFor(() => expect(screen.queryByText(/I would be glad to talk/)).toBeNull());
    expect(document.querySelector('.example')?.textContent).toBe(
      'Hi Alex,\n\nTuesday at 14:00 works.',
    );
  });
});

describe('fitting large text into a phone', () => {
  it("places every row's button the same way", () => {
    expect(actionsBelow(360, 1)).toBe(false);
    expect(actionsBelow(360, 1.3)).toBe(true);
    expect(actionsBelow(412, 1.15)).toBe(false);
  });

  it('caps how much the bar labels grow at 1.15 times', () => {
    expect(chromeScale(1)).toBe(1);
    expect(chromeScale(1.15)).toBe(1);
    expect(chromeScale(2)).toBeCloseTo(0.575);
  });
});
