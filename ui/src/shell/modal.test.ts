import { screen, waitFor } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import { createClient } from '../lib/client/client';
import { type FakeOptions, fakeEngine } from '../test/fake-engine';
import {
  changes,
  dialog,
  mailInDialog,
  renderApp as renderReal,
  settle,
  waitingList,
} from '../test/render';
import { App } from './store.svelte';

/** Mail's items are the dialog's sample here. */
const renderApp = (options: FakeOptions = {}, width = 1440, engine = fakeEngine(options)) =>
  renderReal(options, width, engine, mailInDialog);

const open = async (user: Awaited<ReturnType<typeof renderApp>>['user'], from: string) => {
  await user.click(
    await waitingList().findByRole('button', { name: new RegExp(`^Reply to ${from}`) }),
  );
  return dialog();
};

describe('the modal', () => {
  it('runs through three items, puts one back with Undo and closes after the last', async () => {
    const { user } = await renderApp();
    await open(user, 'Ada Vale');
    expect(dialog().textContent).toContain('1 of 3');

    await user.click(screen.getByRole('button', { name: 'Archive' }));
    await waitFor(() => expect(dialog().textContent).toContain('Draft contract'));
    expect(dialog().textContent).toContain('1 of 2');

    await settle();
    await user.click(screen.getByRole('button', { name: 'Undo' }));
    await waitFor(() => expect(dialog().textContent).toContain('Lunch on Friday?'));
    expect(dialog().textContent).toContain('1 of 3');

    for (const subject of ['Draft contract', 'Walk on Sunday']) {
      await settle();
      await user.click(screen.getByRole('button', { name: 'Archive' }));
      await waitFor(() => expect(dialog().textContent).toContain(subject));
    }
    await settle();
    await user.click(screen.getByRole('button', { name: 'Archive' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    expect(screen.getByText('All clear')).toBeTruthy();
  });

  it('ignores a second press that lands on the item that has just arrived', async () => {
    const { user, engine } = await renderApp();
    await open(user, 'Ada Vale');

    await user.keyboard('e');
    await waitFor(() => expect(dialog().textContent).toContain('Draft contract'));
    await user.keyboard('e');
    await user.click(screen.getByRole('button', { name: 'Archive' }));

    expect(changes(engine)).toHaveLength(1);
    expect(dialog().textContent).toContain('Draft contract');
  });

  it('keeps a draft when closed and opened again', async () => {
    const { user } = await renderApp();
    await open(user, 'Ada Vale');
    await user.click(screen.getByRole('button', { name: 'Reply' }));
    await user.type(screen.getByRole('textbox', { name: 'Your reply' }), 'Friday suits me.');
    await user.click(screen.getByRole('button', { name: 'Close' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());

    await open(user, 'Ada Vale');
    const box = screen.getByRole('textbox', { name: 'Your reply' }) as HTMLTextAreaElement;
    expect(box.value).toBe('Friday suits me.');
  });

  it('asks for a reply before sending an empty one', async () => {
    const { user, engine } = await renderApp();
    await open(user, 'Ada Vale');
    await user.click(screen.getByRole('button', { name: 'Reply' }));
    await user.click(screen.getByRole('button', { name: 'Send reply' }));

    expect(screen.getByRole('alert').textContent).toBe('Write a reply before sending.');
    expect(changes(engine)).toHaveLength(0);
  });

  it('returns focus to the row it was showing', async () => {
    const { user } = await renderApp();
    await open(user, 'Ada Vale');
    await user.keyboard('j');
    await user.keyboard('{Escape}');

    await waitFor(() => expect(document.activeElement?.textContent).toContain('Reply to Ben Orr'));
  });

  it('keeps Tab inside itself', async () => {
    const { user } = await renderApp();
    await open(user, 'Ada Vale');
    for (let i = 0; i < 12; i++) {
      await user.tab();
      expect(dialog().contains(document.activeElement)).toBe(true);
    }
  });
});

describe('opening from a menu', () => {
  it('puts focus in the form and returns it to the New button afterwards', async () => {
    const { user } = await renderApp();
    const button = screen.getByRole('button', { name: 'New' });
    await user.click(button);
    await user.click(screen.getByRole('menuitem', { name: 'Write a mail' }));
    await settle();
    expect(document.activeElement).toBe(screen.getByRole('textbox', { name: 'To' }));

    await user.keyboard('{Escape}{Escape}');
    await waitFor(() => expect(document.activeElement).toBe(button));
  });
});

describe('a late save, made as a dialog closes', () => {
  async function opened() {
    const engine = fakeEngine();
    const app = new App(createClient(engine.transport), mailInDialog);
    await app.refresh();
    app.modal.open({ module: 'mail', id: 'm1' });
    const host = app.modal.host();
    const sent = () =>
      engine.calls
        .filter((c) => c.method === 'module_act' || c.method === 'module_query')
        .map(
          (c) =>
            (c.params as { module: string; name: string }).module +
            ':' +
            (c.params as { name: string }).name,
        );
    return { engine, app, host, sent };
  }

  it('still reaches the module of the item that was open', async () => {
    const { app, host, sent } = await opened();
    app.close(app.find('item'));
    await host.screen.act('archive', { id: 'm1' });
    await host.module().act('opened', { id: 'm1' });
    expect(sent()).toEqual(expect.arrayContaining(['mail:archive', 'mail:opened']));
    expect(sent().filter((s) => s.startsWith(':'))).toEqual([]);
  });

  it('is dropped without a message where that module has gone', async () => {
    const { engine, app, host, sent } = await opened();
    app.close(app.find('item'));
    app.toasts.dismiss();
    engine.modules.find((m) => m.id === 'mail')!.status = { state: 'off' };
    await app.refresh();
    const before = sent().length;
    expect(await host.screen.act('archive', { id: 'm1' })).toBe(false);
    await host.screen.query('list', {});
    await host.module().act('opened', { id: 'm1' });
    expect(sent().slice(before)).toEqual([]);
    expect(app.toasts.current).toBeFalsy();
  });
});
