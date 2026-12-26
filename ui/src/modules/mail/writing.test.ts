/** Mail: a reply written by AI. */
import { screen, waitFor, within } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import type { FakeOptions } from '../../test/fake-engine';
import { renderApp, waitingList } from '../../test/render';

async function reply(options: FakeOptions = {}) {
  const app = await renderApp({ modules: ['mail'], ...options });
  await app.user.click(waitingList().getByRole('button', { name: /^Reply to Ada Vale/ }));
  if (!options.mailDraft)
    await app.user.click(await screen.findByRole('button', { name: 'Reply' }));
  const pane = within(await screen.findByRole('dialog'));
  const field = () => pane.getByRole('textbox') as HTMLTextAreaElement;
  await waitFor(() => expect(field()).toBeTruthy());
  const button = (name: string) => pane.getByRole('button', { name });
  const acts = () =>
    app.engine.calls
      .filter((c) => c.method === 'module_act')
      .map((c) => c.params as unknown as { name: string; input: unknown });
  return { ...app, pane, field, button, acts };
}

describe('a reply written by AI', () => {
  it('is not offered when Mail has no AI', async () => {
    const app = await reply();
    expect(app.pane.queryByRole('button', { name: 'Write with AI' })).toBeNull();
  });

  it('is asked for in the chosen tone, fills the field and is not sent', async () => {
    const app = await reply({ mailAi: true });
    await app.user.click(app.pane.getByRole('radio', { name: 'Warm' }));
    await app.user.click(app.button('Write with AI'));
    await waitFor(() => expect(app.button('Stop')).toBeTruthy());
    expect(app.field().readOnly).toBe(true);
    expect(app.acts()).toEqual([
      expect.objectContaining({ name: 'write_reply', input: { id: 'm1', tone: 'warm' } }),
    ]);

    app.engine.wrote('m1', { state: 'done', tone: 'warm', text: 'Friday is lovely.' });
    await waitFor(() => expect(app.field().value).toBe('Friday is lovely.'));
    expect(app.pane.getByText('Written by AI. Edit anything.')).toBeTruthy();
    expect(app.button('Write again')).toBeTruthy();
    expect(app.acts()).toHaveLength(1);

    await app.user.click(app.button('Send reply'));
    await waitFor(() =>
      expect(app.acts()[1]).toMatchObject({
        name: 'reply',
        input: { id: 'm1', text: 'Friday is lovely.' },
      }),
    );
  });

  it('keeps what was typed so it can be brought back', async () => {
    const app = await reply({ mailAi: true });
    await app.user.type(app.field(), 'My own words');
    await app.user.click(app.button('Write with AI'));
    await waitFor(() => expect(app.button('Stop')).toBeTruthy());
    app.engine.wrote('m1', { state: 'done', tone: 'neutral', text: 'Machine words' });
    await waitFor(() => expect(app.field().value).toBe('Machine words'));
    await app.user.click(app.button('Bring back my text'));
    expect(app.field().value).toBe('My own words');
    expect(app.pane.queryByRole('button', { name: 'Bring back my text' })).toBeNull();
  });

  it('gives back each text that made way, latest first', async () => {
    const app = await reply({ mailAi: true });
    const written = async (text: string) => {
      app.engine.wrote('m1', { state: 'done', tone: 'neutral', text });
      await waitFor(() => expect(app.field().value).toBe(text));
    };
    await app.user.type(app.field(), 'My own words');
    await app.user.click(app.button('Write with AI'));
    await written('First');
    await app.user.type(app.field(), ' edited');
    await app.user.click(app.button('Write again'));
    await written('Second');
    await app.user.click(app.button('Bring back my text'));
    expect(app.field().value).toBe('First edited');
    await app.user.click(app.button('Bring back my text'));
    expect(app.field().value).toBe('My own words');
  });

  it('still gives the text back once AI is gone', async () => {
    const app = await reply({ mailAi: true });
    await app.user.type(app.field(), 'My own words');
    await app.user.click(app.button('Write with AI'));
    app.engine.wrote('m1', { state: 'off' });
    await waitFor(() => expect(app.button('Bring back my text')).toBeTruthy());
    expect(app.pane.queryByRole('button', { name: 'Write with AI' })).toBeNull();
  });

  it('says AI wrote only what AI wrote', async () => {
    const app = await reply({ mailAi: true, mailDraft: true });
    app.engine.wrote('m1', { state: 'done', tone: 'warm', text: 'Friday is lovely.' });
    await waitFor(() => expect(app.field().value).toBe('Friday is lovely.'));
    expect(app.pane.getByText('Written by AI. Edit anything.')).toBeTruthy();
    await app.user.click(app.pane.getByRole('radio', { name: 'Brief' }));
    expect(app.field().value).toBe('Sample words');
    expect(app.pane.getByText('Suggested reply. Edit anything.')).toBeTruthy();
  });

  it('is not sent before it is written', async () => {
    const app = await reply({ mailAi: true, mailDraft: true });
    await app.user.click(app.button('Write with AI'));
    await waitFor(() => expect(app.button('Stop')).toBeTruthy());
    await app.user.click(app.button('Send reply'));
    expect(app.pane.getByText('Wait for the reply, or stop writing it.')).toBeTruthy();
    expect(app.acts().map((a) => a.name)).toEqual(['write_reply']);
  });

  it('can be stopped', async () => {
    const app = await reply({ mailAi: true });
    await app.user.click(app.button('Write with AI'));
    await waitFor(() => expect(app.button('Stop')).toBeTruthy());
    await app.user.click(app.button('Stop'));
    await waitFor(() => expect(app.button('Write with AI')).toBeTruthy());
    expect(app.field().readOnly).toBe(false);
  });

  it('says why it could not be written and can be tried again', async () => {
    const app = await reply({ mailAi: true });
    await app.user.click(app.button('Write with AI'));
    app.engine.wrote('m1', { state: 'failed', reason: 'Claude has reached its usage limit.' });
    await waitFor(() => expect(app.button('Try again')).toBeTruthy());
    expect(app.pane.getByText('Claude has reached its usage limit.')).toBeTruthy();
  });
});
