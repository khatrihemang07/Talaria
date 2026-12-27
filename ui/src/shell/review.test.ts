import { screen, waitFor, within } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import { type FakeOptions, fakeEngine } from '../test/fake-engine';
import {
  dialog,
  mailInDialog,
  mailRow,
  places,
  renderApp as renderReal,
  settle,
  waitingList,
} from '../test/render';

/** Mail's items are the dialog's sample here. */
const renderApp = (options: FakeOptions = {}, width = 1440, engine = fakeEngine(options)) =>
  renderReal(options, width, engine, mailInDialog);

type User = Awaited<ReturnType<typeof renderApp>>['user'];

const openWaiting = (user: User, from: string) =>
  user.click(waitingList().getByRole('button', { name: new RegExp(`^Reply to ${from}`) }));

const mailSettings = async (user: User) => {
  await user.click(screen.getByRole('button', { name: 'Settings' }));
  await user.click(within(dialog('Settings')).getByRole('button', { name: 'Mail' }));
};

const pause = (ms: number) => new Promise((r) => setTimeout(r, ms));

describe('a refresh overtaken by another', () => {
  it('still has the newer data when Undo puts the item back', async () => {
    const { user, engine } = await renderApp();
    await openWaiting(user, 'Ada Vale');
    await user.click(screen.getByRole('button', { name: 'Archive' }));
    await waitFor(() => expect(dialog().textContent).toContain('Draft contract'));

    await settle();
    const first = engine.hold('home');
    await user.click(screen.getByRole('button', { name: 'Undo' }));
    const second = engine.hold('home');
    engine.changed();
    await pause(20);
    first();
    await pause(20);
    expect(screen.queryByRole('dialog')).not.toBeNull();
    second();
    await waitFor(() => expect(dialog().textContent).toContain('Lunch on Friday?'));
  });
});

describe('a failed module', () => {
  const failed = { id: 'mail', reason: 'The mailbox is locked.', retry: 'Still locked.' } as const;

  it('is started again by Retry, showing progress and the new reason', async () => {
    const { user, engine } = await renderApp({ failed });
    await user.click(within(places()).getByRole('button', { name: /^Mail/ }));
    const release = engine.hold('module_set_enabled');
    await user.click(screen.getByRole('button', { name: 'Retry' }));
    expect((screen.getByRole('button', { name: 'Retrying' }) as HTMLButtonElement).disabled).toBe(
      true,
    );
    release();
    await screen.findByText('Still locked.');
    expect(engine.calls).toContainEqual({
      method: 'module_set_enabled',
      params: { id: 'mail', enabled: true },
    });
  });
});

describe('All clear', () => {
  it('says what was handled here, from what the actions reported', async () => {
    const { user } = await renderApp();
    await openWaiting(user, 'Ada Vale');
    for (const _ of [1, 2, 3]) {
      await settle();
      await user.click(screen.getByRole('button', { name: 'Archive' }));
    }
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    expect(screen.getByText('All clear').closest('p')?.textContent).toContain(
      'Archived Ada Vale. Archived Ben Orr. Archived Cleo Park.',
    );
  });

  it('says it plainly when nothing was handled here', async () => {
    await renderApp({ modules: ['money'] });
    expect(screen.getByText('Nothing needs you today.')).toBeTruthy();
  });
});

describe("a module's settings page", () => {
  it('never replaces what is being typed with what was saved earlier', async () => {
    const { user, engine } = await renderApp();
    await mailSettings(user);
    const field = (await screen.findByRole('textbox', { name: 'Signature' })) as HTMLInputElement;
    const release = engine.hold('module_setting_set');
    await user.type(field, ' Q');
    await pause(600);
    await user.type(field, 'uill');
    release();
    await pause(20);
    expect(field.value).toBe('Sam Quill');
    await waitFor(() =>
      expect(engine.calls.filter((c) => c.method === 'module_setting_set').at(-1)?.params).toEqual({
        id: 'mail',
        key: 'signature',
        value: 'Sam Quill',
      }),
    );
    expect(field.value).toBe('Sam Quill');
  });
});

describe("a module's data", () => {
  it('is removed on the Data page, after confirmation', async () => {
    const { user, engine } = await renderApp();
    await user.click(screen.getByRole('button', { name: 'Settings' }));
    await user.click(within(dialog('Settings')).getByRole('button', { name: 'Data' }));
    await user.click(screen.getByRole('button', { name: 'Remove Mail data' }));
    expect(engine.calls.some((c) => c.method === 'module_data_remove')).toBe(false);
    await user.click(screen.getByRole('button', { name: 'Remove data' }));
    await waitFor(() =>
      expect(engine.calls).toContainEqual({ method: 'module_data_remove', params: { id: 'mail' } }),
    );
  });
});

describe('rules that live in the engine', () => {
  it("shows the engine's refusal at the field it concerns", async () => {
    const { user } = await renderApp();
    await user.click(screen.getByRole('button', { name: 'New' }));
    await user.click(screen.getByRole('menuitem', { name: 'Write a mail' }));
    await user.type(screen.getByRole('textbox', { name: 'To' }), 'nobody');
    await user.type(screen.getByRole('textbox', { name: 'Message' }), 'Hello');
    await user.click(screen.getByRole('button', { name: 'Send' }));

    await waitFor(() =>
      expect(within(dialog()).getByRole('alert').textContent).toBe('Enter a full email address.'),
    );
    const to = screen.getByRole('textbox', { name: 'To' });
    expect(to.getAttribute('aria-invalid')).toBe('true');
    expect(document.activeElement).toBe(to);
  });
});

describe('a setting saved while the engine has gone', () => {
  it('is handled like any other change', async () => {
    const { user, engine } = await renderApp();
    engine.drop();
    await user.click(screen.getByRole('button', { name: 'Dark mode' }));
    await screen.findByText(/Showing what was last known/);
    expect(document.documentElement.getAttribute('data-theme')).toBe('light');
  });
});

describe('searching settings', () => {
  it('leads to a row of the same name', async () => {
    const { user } = await renderApp();
    await user.click(screen.getByRole('button', { name: 'Settings' }));
    await user.type(screen.getByRole('searchbox'), 'remove mail');
    await user.click(screen.getByRole('button', { name: /^Remove Mail data/ }));
    await waitFor(() =>
      expect(document.querySelector('[data-set="Remove Mail data"]')).not.toBeNull(),
    );
  });
});

describe('an item opened from new mail', () => {
  it('opens in Mail, and returns focus to its row on closing', async () => {
    const { user } = await renderReal({ fresh: true });
    await user.click(
      within(screen.getByRole('region', { name: 'New mail' })).getByRole('button', {
        name: /Ben Orr/,
      }),
    );
    const mail = await screen.findByRole('region', { name: 'Open mail' });
    await within(mail).findByRole('heading', { name: 'Draft contract' });
    await waitFor(() => expect(document.activeElement).toBe(mail));
    await user.keyboard('{Escape}');
    await waitFor(() => expect(document.activeElement).toBe(mailRow(/Draft contract/)));
  });
});
