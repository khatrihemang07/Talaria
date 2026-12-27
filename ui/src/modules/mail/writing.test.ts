/** Mail: a reply written by AI. */
import { screen, waitFor, within } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';
import type { FakeOptions } from '../../test/fake-engine';
import { mailRow, places, renderApp } from '../../test/render';
import { mail } from './index';

async function reply(options: FakeOptions = {}) {
  const app = await renderApp({ modules: ['mail'], ...options });
  await app.user.click(within(places()).getByRole('button', { name: /^Mail/ }));
  await app.user.click(mailRow(/Lunch on Friday/));
  const pane = within(await screen.findByRole('region', { name: 'Open mail' }));
  await app.user.click(await pane.findByRole('button', { name: 'Reply' }));
  const field = () =>
    pane.getByRole('textbox', { name: /reply|Written by AI/i }) as HTMLTextAreaElement;
  await waitFor(() => expect(field()).toBeTruthy());
  const button = (name: string) => pane.getByRole('button', { name });
  const acts = () =>
    app.engine.calls
      .filter((c) => c.method === 'module_act')
      // Said once when the mail is shown, and no part of replying.
      .filter((c) => (c.params as { name: string }).name !== 'opened')
      .map((c) => c.params as unknown as { name: string; input: unknown });
  return { ...app, pane, field, button, acts };
}

const MINE = 'My own words';

describe('a reply written by AI', () => {
  it('is not offered when Mail has no AI', async () => {
    const app = await reply();
    expect(app.pane.queryByRole('button', { name: 'Write with AI' })).toBeNull();
  });

  it('is asked for in the chosen tone, fills the field and is sent only by the user', async () => {
    const app = await reply({ mailAi: true });
    await app.user.click(app.pane.getByRole('radio', { name: 'Warm' }));
    await app.user.click(app.button('Write with AI'));
    await waitFor(() => expect(app.pane.getByText('Writing a reply')).toBeTruthy());
    expect(app.acts()).toEqual([
      expect.objectContaining({
        name: 'write_reply',
        input: { id: 'm1', tone: 'warm', instruction: '' },
      }),
    ]);

    app.engine.wrote('m1', 'Friday is lovely.', 'warm');
    await waitFor(() => expect(app.field().value).toBe('Friday is lovely.'));
    const heading = app.pane.getByText('Written by AI. Edit anything.');
    expect(heading.closest('[aria-live]')).toBeTruthy();
    expect(app.acts()).toHaveLength(1);

    await app.user.type(app.field(), ' Ada');
    await app.user.click(app.button('Send reply'));
    await waitFor(() =>
      expect(app.acts()[1]).toMatchObject({
        name: 'reply',
        input: {
          id: 'm1',
          text: 'Friday is lovely. Ada',
          all: false,
          written: 1,
          to: ['ada@example.com'],
        },
      }),
    );
  });

  it('leaves what is there until it arrives, and then either can be used', async () => {
    const app = await reply({ mailAi: true });
    await app.user.type(app.field(), MINE);
    await app.user.click(app.button('Write with AI'));
    await waitFor(() => expect(app.button('Stop')).toBeTruthy());
    expect(app.field().value).toBe(MINE);
    app.engine.wrote('m1', 'Machine words');
    await waitFor(() => expect(app.field().value).toBe('Machine words'));

    await app.user.click(app.button('Use my text'));
    expect(app.field().value).toBe(MINE);
    expect(app.pane.getByText('Your reply')).toBeTruthy();
    await app.user.click(app.button('Use the AI reply'));
    expect(app.field().value).toBe('Machine words');
  });

  it('keeps the last reply and what was typed when stopped or failing', async () => {
    const app = await reply({ mailAi: true });
    await app.user.type(app.field(), MINE);
    app.engine.wrote('m1', 'First');
    await waitFor(() => expect(app.field().value).toBe('First'));
    await app.user.click(app.button('Write again'));
    await waitFor(() => expect(app.button('Stop')).toBeTruthy());
    await app.user.click(app.button('Stop'));
    await waitFor(() => expect(app.button('Write again')).toBeTruthy());
    expect(app.field().value).toBe('First');

    app.engine.writing('m1', { state: 'failed', reason: 'Claude has reached its usage limit.' });
    await waitFor(() => expect(app.button('Try again')).toBeTruthy());
    expect(app.pane.getByText('Claude has reached its usage limit.')).toBeTruthy();
    expect(app.field().value).toBe('First');
    await app.user.click(app.button('Use my text'));
    expect(app.field().value).toBe(MINE);
  });

  it('leaves the field to whoever is typing when the reply arrives', async () => {
    const app = await reply({ mailAi: true });
    await app.user.click(app.button('Write with AI'));
    await waitFor(() => expect(app.button('Stop')).toBeTruthy());
    await app.user.type(app.field(), 'first');
    app.engine.wrote('m1', 'Machine words');
    await waitFor(() => expect(app.button('Use the AI reply')).toBeTruthy());
    await app.user.type(app.field(), ' second');
    expect(app.field().value).toBe('first second');
    await app.user.click(app.button('Use the AI reply'));
    expect(app.field().value).toBe('Machine words');
    await app.user.click(app.button('Use my text'));
    expect(app.field().value).toBe('first second');
  });

  it('is as tall as the text it shows', async () => {
    const tall = vi
      .spyOn(HTMLTextAreaElement.prototype, 'scrollHeight', 'get')
      .mockImplementation(function (this: HTMLTextAreaElement) {
        return this.value.length;
      });
    const app = await reply({ mailAi: true });
    await app.user.type(app.field(), MINE);
    app.engine.wrote('m1', 'x'.repeat(200));
    await waitFor(() => expect(app.field().style.height).toBe('202px'));
    await app.user.click(app.button('Use my text'));
    await waitFor(() => expect(app.field().style.height).toBe(`${MINE.length + 2}px`));
    tall.mockRestore();
  });

  it('keeps an edited reply when asked for another', async () => {
    const app = await reply({ mailAi: true });
    app.engine.wrote('m1', 'First');
    await waitFor(() => expect(app.field().value).toBe('First'));
    await app.user.type(app.field(), ' edited');
    await app.user.click(app.button('Write again'));
    app.engine.wrote('m1', 'Second');
    await waitFor(() => expect(app.field().value).toBe('Second'));
    await app.user.click(app.button('Use my text'));
    expect(app.field().value).toBe('First edited');
  });

  it('keeps the tone fixed while it writes, and says AI wrote only what it wrote', async () => {
    const app = await reply({ mailAi: true });
    await app.user.type(app.field(), MINE);
    expect(app.pane.getByText('Your reply')).toBeTruthy();
    await app.user.click(app.button('Write with AI'));
    await waitFor(() => expect(app.button('Stop')).toBeTruthy());
    expect(app.field().value).toBe(MINE);
    expect((app.pane.getByRole('radio', { name: 'Warm' }) as HTMLButtonElement).disabled).toBe(
      true,
    );
    app.engine.wrote('m1', 'Friday is lovely.');
    await waitFor(() => expect(app.field().value).toBe('Friday is lovely.'));
    await app.user.click(app.pane.getByRole('radio', { name: 'Brief' }));
    expect(app.field().value).toBe('Friday is lovely.');
    expect(app.pane.getByText('Written by AI. Edit anything.')).toBeTruthy();
  });

  it('passes on the one line about what it should say', async () => {
    const app = await reply({ mailAi: true });
    await app.user.type(app.pane.getByRole('textbox', { name: /What should it say/ }), 'Say yes');
    await app.user.click(app.button('Write with AI'));
    await waitFor(() => expect(app.acts()[0]).toMatchObject({ input: { instruction: 'Say yes' } }));
  });

  it('keeps the keyboard on the same button throughout, and shows no message over it', async () => {
    const app = await reply({ mailAi: true });
    const button = app.button('Write with AI');
    button.focus();
    await app.user.keyboard('{Enter}');
    await waitFor(() => expect(button.textContent?.trim()).toBe('Stop'));
    expect(document.activeElement).toBe(button);
    app.engine.wrote('m1', 'Done');
    await waitFor(() => expect(button.textContent?.trim()).toBe('Write again'));
    expect(document.activeElement).toBe(button);
    expect(screen.queryByText(/Writing a reply to/)).toBeNull();
  });

  it('cannot be asked for once AI is gone, and what it wrote stays', async () => {
    const app = await reply({ mailAi: true });
    app.engine.wrote('m1', 'Friday is lovely.');
    await waitFor(() => expect(app.button('Write again')).toBeTruthy());
    app.engine.writing('m1', { state: 'off' });
    await waitFor(() => expect(app.pane.queryByRole('button', { name: 'Write again' })).toBeNull());
    expect(app.field().value).toBe('Friday is lovely.');
  });
});

describe('without events', () => {
  it('asks again while AI is writing or answering', () => {
    const open = (writing: string, asking = 'idle') =>
      mail.arriving!({
        messages: [],
        writing: { state: writing },
        record: { asking: { state: asking } },
      });
    expect(open('busy')).toBe(true);
    expect(open('ready', 'busy')).toBe(true);
    expect(open('ready')).toBe(false);
  });
});
