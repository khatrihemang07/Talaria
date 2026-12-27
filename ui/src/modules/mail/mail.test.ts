/** Mail's screens: what is read and when, the list's states, replying, files and the account. */
import { fireEvent, screen, waitFor, within } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { type FakeOptions, fakeEngine, PHONE } from '../../test/fake-engine';
import { ME, mailFile, mailMessage, mailThread, person } from '../../test/fake-mail';
import { changes, mailRow, places, renderApp, settle } from '../../test/render';
import { forgetSaving } from './saving.svelte';

afterEach(() => {
  vi.restoreAllMocks();
  delete window.TalariaAndroid;
  forgetSaving();
});

type App = Awaited<ReturnType<typeof renderApp>>;

async function inMail(options: FakeOptions = {}, width = 1440, engine = fakeEngine(options)) {
  const app = await renderApp({ modules: ['mail'], ...options }, width, engine);
  await app.user.click(within(places()).getByRole('button', { name: /^Mail/ }));
  return app;
}
const row = mailRow;
/** The form of a new mail is a dialog; an open mail stands in the screen. */
const dialog = () =>
  screen.queryByRole('dialog') ?? screen.getByRole('region', { name: 'Open mail' });
const pane = () => within(dialog());
async function open(app: App, name = /Lunch on Friday/) {
  await app.user.click(row(name));
  await screen.findByRole('region', { name: 'Open mail' });
}
const named = (engine: ReturnType<typeof fakeEngine>, name: string) =>
  changes(engine)
    .map((c) => c.params as unknown as { name: string; input: unknown })
    .filter((p) => p.name === name)
    .map((p) => p.input);
const acts = (engine: ReturnType<typeof fakeEngine>) =>
  engine.calls
    .filter((c) => c.method === 'module_act')
    .map((c) => c.params as unknown as { name: string; input: { id?: string } });
const opened = (engine: ReturnType<typeof fakeEngine>) =>
  acts(engine)
    .filter((a) => a.name === 'opened')
    .map((a) => a.input.id);

/** Keep one conversation's answers waiting until let go. */
function holding(engine: ReturnType<typeof fakeEngine>, id: string) {
  let release = () => {};
  const gate = new Promise<void>((resolve) => {
    release = resolve;
  });
  const send = engine.transport.send.bind(engine.transport);
  engine.transport.send = async (method, params) => {
    const answer = await send(method, params);
    const asked = params as { name?: string; input?: { id?: string } } | null;
    if (asked?.name === 'conversation' && asked.input?.id === id) await gate;
    return answer;
  };
  return () => release();
}

const interview = () => {
  const t = mailThread('t1', 'Priya Raman', 'Interview on Tuesday?');
  const priya = person('Priya Raman');
  t.messages = [
    mailMessage({ id: 'a', from: priya, text: 'First words', at: '2026-12-22T09:00' }),
    mailMessage({
      id: 'b',
      from: person('Sam Quill', ME),
      mine: true,
      to: [priya],
      text: 'My answer',
      at: '2026-12-23T09:00',
    }),
    mailMessage({
      id: 'c',
      from: priya,
      cc: [person('Lee Ko')],
      text: 'Newest words, see https://example.com/book.',
      at: '2026-12-24T09:00',
    }),
  ];
  t.replyAll = [priya, person('Lee Ko')];
  return t;
};

describe('reading a mail', () => {
  it('shows its subject and sender at once, then what it says', async () => {
    const engine = fakeEngine({ modules: ['mail'] });
    const release = holding(engine, 'm1');
    const app = await inMail({}, 1440, engine);
    await open(app);
    expect(pane().getByRole('heading', { name: 'Lunch on Friday?' })).toBeTruthy();
    expect(pane().getByText('Reading')).toBeTruthy();
    expect(dialog().textContent).toContain('Ada Vale');
    release();
    await pane().findByText('Hello, this is Ada Vale.');
  });

  it('says it was seen once, and not for the neighbours read ahead', async () => {
    const app = await inMail();
    await open(app);
    await pane().findByText('Hello, this is Ada Vale.');
    await waitFor(() => expect(opened(app.engine)).toEqual(['m1']));
    app.engine.changed();
    await new Promise((r) => setTimeout(r, 30));
    expect(opened(app.engine)).toEqual(['m1']);
    await app.user.keyboard('j');
    await waitFor(() => expect(opened(app.engine)).toEqual(['m1', 'm2']));
  });

  it('never puts a late answer on another mail', async () => {
    const engine = fakeEngine({ modules: ['mail'] });
    const release = holding(engine, 'm1');
    const app = await inMail({}, 1440, engine);
    await open(app);
    await app.user.keyboard('j');
    await pane().findByText('Hello, this is Ben Orr.');
    release();
    await new Promise((r) => setTimeout(r, 30));
    expect(dialog().textContent).not.toContain('Hello, this is Ada Vale.');
  });

  it('keeps what it showed while reading again', async () => {
    const app = await inMail();
    await open(app);
    await pane().findByText('Hello, this is Ada Vale.');
    holding(app.engine, 'm1');
    app.engine.changed();
    await new Promise((r) => setTimeout(r, 30));
    expect(pane().getByText('Hello, this is Ada Vale.')).toBeTruthy();
    expect(pane().queryByText('Reading')).toBeNull();
  });

  it('says when a mail has gone', async () => {
    const app = await inMail();
    await open(app);
    await pane().findByText('Hello, this is Ada Vale.');
    app.engine.mail.threads.splice(0, 1);
    app.engine.changed();
    await pane().findByText('That mail is no longer here.');
    expect(pane().queryByRole('button', { name: 'Archive' })).toBeNull();
  });

  it('opens one from Activity that no list holds', async () => {
    const gone = mailThread('m9', 'Zed Ash', 'Old plans');
    gone.inInbox = false;
    const app = await renderApp({
      modules: ['mail'],
      mail: { threads: [gone] },
      activity: [{ title: 'Archived', item: { module: 'mail', id: 'm9' } }],
    });
    await app.user.click(screen.getByRole('button', { name: /^Archived/ }));
    await pane().findByText('Hello, this is Zed Ash.');
    expect(pane().getByRole('button', { name: 'Move to inbox' })).toBeTruthy();
  });

  it('opens the newest mail, and the older ones on request', async () => {
    const app = await inMail({ mail: { threads: [interview()] } });
    await open(app, /Interview on Tuesday/);
    await pane().findByText(/Newest words/);
    const older = pane().getByRole('button', { name: /^Priya Raman First words/ });
    expect(older.getAttribute('aria-expanded')).toBe('false');
    await app.user.click(older);
    expect(older.getAttribute('aria-expanded')).toBe('true');
    expect(pane().getByText('First words', { selector: '.plain' })).toBeTruthy();
  });

  it('keeps the newest mail that has gone open above one that has not', async () => {
    const t = interview();
    t.messages.push(
      mailMessage({
        id: 'd',
        from: person('Sam Quill', ME),
        mine: true,
        text: 'On its way',
        delivery: { state: 'waiting' },
      }),
    );
    const app = await inMail({ mail: { threads: [t] } });
    await open(app, /Interview on Tuesday/);
    await pane().findByText(/Newest words/, { selector: '.plain' });
    expect(pane().getByText('On its way', { selector: '.plain' })).toBeTruthy();
  });

  it('opens links outside, and Return on a link does not act', async () => {
    const outside = vi.spyOn(window, 'open').mockReturnValue(null);
    const app = await inMail({ mail: { threads: [interview()] } });
    await open(app, /Interview on Tuesday/);
    const link = await screen.findByRole('link', { name: 'https://example.com/book' });
    link.focus();
    await app.user.keyboard('{Enter}');
    expect(outside).toHaveBeenCalledWith(
      'https://example.com/book',
      '_blank',
      'noopener,noreferrer',
    );
    expect(pane().queryByRole('textbox', { name: /Your reply|Written by AI/ })).toBeNull();
    await app.user.click(pane().getByRole('button', { name: 'Open in Gmail' }));
    expect(outside).toHaveBeenLastCalledWith(
      'https://mail.google.com/mail/u/0/#all/t1',
      '_blank',
      'noopener,noreferrer',
    );
  });

  it('keeps a designed mail in a shadow root that follows the theme, links and all', async () => {
    const outside = vi.spyOn(window, 'open').mockReturnValue(null);
    const t = mailThread('h1', 'Ivy Lane', 'Designed');
    t.messages[0]!.html =
      '<html data-dm="native"><body><p>Designed words</p><a href="https://example.com/x">Go</a></body></html>';
    const app = await inMail({ mail: { threads: [t] } });
    await open(app, /Designed/);
    const root = () => dialog().querySelector<HTMLElement>('.mailframe')!.shadowRoot!;
    await waitFor(() => expect(root().textContent).toContain('Designed words'));
    const page = root().querySelector('mail-html')!;
    expect(page.hasAttribute('data-dark')).toBe(false);
    // The testing library's own pointer cannot climb out of a shadow root.
    const link = root().querySelector('a')!;
    fireEvent.click(link);
    expect(outside).toHaveBeenCalledOnce();
    // Keys pressed on the mail still reach the app.
    link.focus();
    fireEvent.keyDown(link, { key: 'Escape', composed: true });
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  });
});

describe('a mail that tries something', () => {
  it('shows its plain words if its design cannot be drawn', async () => {
    const t = mailThread('h1', 'Ivy Lane', 'Designed');
    t.messages[0]!.html = '<body>x</body>';
    t.messages[0]!.text = 'The plain words';
    const app = await inMail({ mail: { threads: [t] } });
    vi.spyOn(DOMParser.prototype, 'parseFromString').mockImplementation(() => {
      throw new Error('broken');
    });
    await open(app, /Designed/);
    await pane().findByText('The plain words', { selector: '.plain' });
  });

  it('asks before a link that goes elsewhere than it says', async () => {
    const outside = vi.spyOn(window, 'open').mockReturnValue(null);
    const t = mailThread('h1', 'Ivy Lane', 'Designed');
    t.messages[0]!.html = '<body><a href="https://evil.example/">bank.example</a></body>';
    const app = await inMail({ mail: { threads: [t] } });
    await open(app, /Designed/);
    const root = () => dialog().querySelector<HTMLElement>('.mailframe')!.shadowRoot!;
    await waitFor(() => expect(root().querySelector('a')).toBeTruthy());
    fireEvent.click(root().querySelector('a')!);
    await screen.findByText('This link goes to evil.example');
    expect(outside).not.toHaveBeenCalled();
    await settle();
    await app.user.click(screen.getByRole('button', { name: 'Open' }));
    expect(outside).toHaveBeenCalledWith('https://evil.example/', '_blank', 'noopener,noreferrer');
  });
});

describe('the list', () => {
  it('asks the engine for each place and for the next page', async () => {
    const read = mailThread('m2', 'Ben Orr', 'Draft contract');
    read.unread = false;
    const threads = [mailThread('m1', 'Ada Vale', 'Lunch on Friday?'), read];
    const app = await inMail({ mail: { threads, page: 1 } });
    await app.user.click(screen.getByRole('button', { name: 'All mail' }));
    await waitFor(() => expect(row(/Lunch on Friday/)).toBeTruthy());
    expect(screen.queryByRole('button', { name: /Draft contract/ })).toBeNull();
    await app.user.click(screen.getByRole('button', { name: 'Show more' }));
    await waitFor(() => expect(row(/Draft contract/)).toBeTruthy());
    expect(screen.queryByRole('button', { name: 'Show more' })).toBeNull();
    await app.user.click(screen.getByRole('button', { name: 'Unread' }));
    await waitFor(() =>
      expect(screen.queryByRole('button', { name: /Draft contract/ })).toBeNull(),
    );
    expect(app.engine.calls).toContainEqual({
      method: 'module_query',
      params: { module: 'mail', name: 'list', input: { place: 'unread' } },
    });
  });

  it('marks how many, files, and what was not sent', async () => {
    const t = interview();
    t.messages[2]!.files = [mailFile()];
    t.messages[1]!.delivery = { state: 'failed', reason: 'Refused.' };
    const app = await inMail({ mail: { threads: [t] } });
    expect(row(/Interview on Tuesday/).closest('.f-row')?.textContent).toContain('Not sent');
    await app.user.click(screen.getByRole('button', { name: 'All mail' }));
    await waitFor(() => expect(row(/Interview on Tuesday/).textContent).toContain('Has files.'));
    const item = row(/Interview on Tuesday/);
    expect(item.textContent).toContain('Priya Raman3');
    expect(item.textContent).toContain('Has files.');
    expect(item.textContent).toContain('Not sent');
  });

  it.each([
    [{ state: 'loading', have: 12, reason: null } as const, /12 conversations so far/],
    [{ state: 'behind', reason: 'No connection.' } as const, /No connection\. Last checked/],
    [{ state: 'signed_out', reason: 'Google signed you out.' } as const, /signed you out/],
  ])('says how the mailbox is: %o', async (status, said) => {
    await inMail({ mail: { mailbox: { status } } });
    expect(screen.getByText(said)).toBeTruthy();
    expect(row(/Lunch on Friday/)).toBeTruthy();
  });

  it.each([
    { state: 'loading', have: 0, reason: 'Google did not answer.' } as const,
    { state: 'behind', reason: 'Google did not answer.' } as const,
  ])('never calls an inbox empty that could not be fetched: $state', async (status) => {
    const app = await inMail({ mail: { threads: [], mailbox: { status, checkedAt: null } } });
    expect(screen.queryByText('Your inbox is empty')).toBeNull();
    expect(screen.getByText('Your mail could not be fetched yet')).toBeTruthy();
    await app.user.click(screen.getByRole('button', { name: 'Try again' }));
    await waitFor(() => expect(named(app.engine, 'check_now')).toHaveLength(1));
  });

  it('checks again on request while behind', async () => {
    const app = await inMail({
      mail: { mailbox: { status: { state: 'behind', reason: 'No connection.' } } },
    });
    await app.user.click(screen.getByRole('button', { name: 'Check now' }));
    await waitFor(() => expect(named(app.engine, 'check_now')).toHaveLength(1));
  });

  it('leads to connecting an account on the Mac, and says where on a phone', async () => {
    const mailbox = { status: { state: 'disconnected' as const, reason: null }, address: null };
    const app = await inMail({ mail: { mailbox } });
    await app.user.click(screen.getByRole('button', { name: 'Connect Google account' }));
    await screen.findByRole('button', { name: 'Choose client file' });
    document.body.innerHTML = '';

    await inMail({ mail: { mailbox }, device: PHONE }, 390);
    expect(screen.getByText('Connect it on your Mac to read mail here.')).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Connect Google account' })).toBeNull();
  });
});

describe('replying', () => {
  async function writing(app: App) {
    await open(app, /Interview on Tuesday/);
    await app.user.click(await screen.findByRole('button', { name: 'Reply' }));
    return () => pane().getByRole('textbox', { name: 'Your reply' }) as HTMLTextAreaElement;
  }

  it('says who it goes to, and offers everyone only where that differs', async () => {
    const app = await inMail({ mail: { threads: [interview()] } });
    const field = await writing(app);
    const to = () => dialog().querySelector('.draft .to')?.textContent;
    expect(to()).toBe('To Priya Raman <priya@example.com>');
    expect(dialog().textContent).not.toContain('Replies go to a different address');
    await app.user.click(pane().getByRole('switch', { name: 'Reply to all' }));
    expect(to()).toBe('To Priya Raman <priya@example.com>, Lee Ko <lee@example.com>');
    await app.user.type(field(), 'Both suit me');
    await settle();
    await app.user.click(pane().getByRole('button', { name: 'Send reply' }));
    await waitFor(() =>
      expect(named(app.engine, 'reply')).toEqual([
        {
          id: 't1',
          text: 'Both suit me',
          all: true,
          written: null,
          to: ['priya@example.com', 'lee@example.com'],
        },
      ]),
    );
  });

  it('says plainly when replies go to another address than the sender’s', async () => {
    const t = interview();
    const thief = person('Priya', 'thief@evil.example');
    t.replyTo = [thief];
    t.replyAll = [thief];
    const app = await inMail({ mail: { threads: [t] } });
    await writing(app);
    expect(dialog().querySelector('.draft .to')?.textContent).toBe('To Priya <thief@evil.example>');
    expect(pane().getByText(/Replies go to a different address/).textContent).toContain(
      'thief@evil.example',
    );
  });

  it('keeps the words when the engine says who it goes to has changed', async () => {
    const app = await inMail({ mail: { threads: [interview()] } });
    const field = await writing(app);
    await app.user.type(field(), 'Tuesday works');
    await settle();
    const changed = 'This conversation has changed. Check who the reply goes to, then send again.';
    app.engine.refuse('module_act', changed);
    await app.user.click(pane().getByRole('button', { name: 'Send reply' }));
    await waitFor(() => expect(pane().getByRole('alert').textContent).toBe(changed));
    expect(field().value).toBe('Tuesday works');
  });

  it('offers no switch where there is nobody else', async () => {
    const app = await inMail();
    await open(app);
    await app.user.click(await screen.findByRole('button', { name: 'Reply' }));
    expect(pane().queryByRole('switch')).toBeNull();
  });

  it.each(['the mail', 'the message'])('gives the words back on Undo from %s', async (from) => {
    const app = await inMail({ mail: { threads: [interview()] } });
    const field = await writing(app);
    await app.user.type(field(), 'Tuesday works');
    await settle();
    await app.user.click(pane().getByRole('button', { name: 'Send reply' }));
    await pane().findByText('Waiting to send.');
    expect(screen.getByText('Sending to Priya Raman.')).toBeTruthy();
    expect(pane().queryByRole('textbox', { name: /Your reply|Written by AI/ })).toBeNull();
    await settle();
    const buttons = screen.getAllByRole('button', { name: 'Undo' });
    const inside = buttons.find((b) => b.closest('.delivery'))!;
    const toast = buttons.find((b) => b.closest('.toast'))!;
    await app.user.click(from === 'the mail' ? inside : toast);
    await waitFor(() => expect(field().value).toBe('Tuesday works'));
    expect(pane().queryByText('Waiting to send.')).toBeNull();
  });

  async function send(app: App, words = 'Tuesday works') {
    const field = await writing(app);
    await app.user.type(field(), words);
    await settle();
    await app.user.click(pane().getByRole('button', { name: 'Send reply' }));
    await pane().findByText('Waiting to send.');
    await settle();
    return field;
  }
  const times = (words: string) =>
    [...dialog().querySelectorAll('.plain, textarea')].filter((e) =>
      ((e as HTMLTextAreaElement).value ?? e.textContent ?? '').includes(words),
    ).length;

  it('shows the words once after Undo, and discards the held copy', async () => {
    const app = await inMail({ mail: { threads: [interview()] } });
    const field = await send(app);
    await app.user.click(
      screen.getAllByRole('button', { name: 'Undo' }).find((b) => b.closest('.toast'))!,
    );
    await waitFor(() => expect(field().value).toBe('Tuesday works'));
    await waitFor(() => expect(named(app.engine, 'discard_unsent')).toHaveLength(1));
    expect(times('Tuesday works')).toBe(1);
  });

  it('offers Undo on a waiting mail after a reload, and gives the words back', async () => {
    const engine = fakeEngine({ modules: ['mail'], mail: { threads: [interview()] } });
    await send(await inMail({}, 1440, engine));
    document.body.innerHTML = '';
    const app = await inMail({}, 1440, engine);
    await open(app, /Interview on Tuesday/);
    await app.user.click(await pane().findByRole('button', { name: 'Undo' }));
    const field = await pane().findByRole('textbox', { name: 'Your reply' });
    await waitFor(() => expect((field as HTMLTextAreaElement).value).toBe('Tuesday works'));
    expect(times('Tuesday works')).toBe(1);
  });

  const held = () => {
    const t = interview();
    t.messages[1]!.delivery = { state: 'held' };
    t.messages[1]!.text = 'Held words';
    return t;
  };

  it('keeps a mail taken back elsewhere, to edit, send or discard', async () => {
    const app = await inMail({ mail: { threads: [held()] } });
    expect(row(/Interview on Tuesday/).textContent).toContain('Not sent');
    await open(app, /Interview on Tuesday/);
    await pane().findByText('Not sent. You took it back.');
    // Where Send would send it, in full.
    expect(dialog().querySelector('.delivery .to')?.textContent).toBe(
      'To Priya Raman <priya@example.com>',
    );
    await app.user.click(pane().getByRole('button', { name: 'Send' }));
    await pane().findByText('Sending');
    expect(named(app.engine, 'send_again')).toEqual([{ id: 'b' }]);
  });

  it('puts a held mail back in the box without writing over what is there', async () => {
    const app = await inMail({ mail: { threads: [held()] } });
    const field = await writing(app);
    await app.user.type(field(), 'Newer words');
    await settle();
    await app.user.click(pane().getByRole('button', { name: 'Edit' }));
    await waitFor(() => expect(field().value).toBe('Held words\n\nNewer words'));
    expect(named(app.engine, 'discard_unsent')).toEqual([{ id: 'b' }]);
    expect(pane().queryByText('Not sent. You took it back.')).toBeNull();
    expect(document.activeElement).toBe(field());
  });

  it('has the words in the box before the copy goes, and never twice if it stays', async () => {
    const app = await inMail({ mail: { threads: [held()] } });
    await open(app, /Interview on Tuesday/);
    await pane().findByText('Not sent. You took it back.');
    app.engine.refuse('module_act', 'That could not be discarded.');
    await app.user.click(pane().getByRole('button', { name: 'Edit' }));
    await screen.findByText('That could not be discarded.');
    const field = () => pane().getByRole('textbox', { name: 'Your reply' }) as HTMLTextAreaElement;
    await waitFor(() => expect(field().value).toBe('Held words'));
    expect(pane().getByText('Not sent. You took it back.')).toBeTruthy();
    await settle();
    await app.user.click(pane().getByRole('button', { name: 'Edit' }));
    await waitFor(() => expect(pane().queryByText('Not sent. You took it back.')).toBeNull());
    expect(field().value).toBe('Held words');
  });

  it('keeps what is typed while the copy is being discarded', async () => {
    const app = await inMail({ mail: { threads: [held()] } });
    await writing(app);
    const release = app.engine.hold('module_act');
    await app.user.click(pane().getByRole('button', { name: 'Edit' }));
    const field = () => pane().getByRole('textbox', { name: 'Your reply' }) as HTMLTextAreaElement;
    await app.user.type(field(), ' and more');
    release();
    await new Promise((r) => setTimeout(r, 30));
    expect(field().value).toBe('Held words and more');
  });

  async function write(app: App, to: string, subject: string, body: string) {
    await app.user.click(screen.getByRole('button', { name: 'Write a mail' }));
    await app.user.type(pane().getByRole('textbox', { name: 'To' }), to);
    await app.user.type(pane().getByRole('textbox', { name: 'Subject' }), subject);
    await app.user.type(pane().getByRole('textbox', { name: 'Message' }), body);
    await settle();
    await app.user.click(pane().getByRole('button', { name: 'Send' }));
    await screen.findByText(`Sending to ${to}.`);
    await settle();
  }
  const form = () =>
    ['To', 'Subject', 'Message'].map(
      (name) => (pane().getByRole('textbox', { name }) as HTMLInputElement).value,
    );
  const TO = 'a@example.com, b@example.com';

  it('brings a new mail back whole on Undo from the toast', async () => {
    const app = await inMail();
    await write(app, TO, 'Plans', 'See you');
    await app.user.click(screen.getByRole('button', { name: 'Undo' }));
    await screen.findByRole('dialog');
    await waitFor(() => expect(form()).toEqual([TO, 'Plans', 'See you']));
    expect(app.engine.mail.threads.map((t) => t.subject)).not.toContain('Plans');
  });

  it('takes the toast away once the send was undone elsewhere', async () => {
    const app = await inMail({ mail: { threads: [interview()] } });
    await send(app);
    expect(screen.getByText('Sending to Priya Raman.')).toBeTruthy();
    app.engine.mail.takeBack(`send:${app.engine.mail.thread('t1').messages.at(-1)!.id}`);
    app.engine.changed();
    await waitFor(() => expect(screen.queryByText('Sending to Priya Raman.')).toBeNull());
  });

  it('never brings the words back twice, though a second Undo is answered as done', async () => {
    const app = await inMail();
    await write(app, TO, 'Plans', 'See you');
    const toast = screen.getByRole('button', { name: 'Undo' });
    // Taken back and discarded on another device, unheard of here.
    const made = app.engine.mail.threads.findIndex((t) => t.subject === 'Plans');
    app.engine.mail.threads.splice(made, 1);
    app.engine.mail.takeBack = () => {};
    await app.user.click(toast);
    await settle();
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it.each(['the toast', 'the mail'])(
    'leaves the box as it was when Undo from %s comes too late',
    async (from) => {
      const app = await inMail({ mail: { threads: [interview()] } });
      await send(app);
      app.engine.refuse('undo', '', 'not_found');
      const buttons = screen.getAllByRole('button', { name: 'Undo' });
      const wanted = from === 'the toast' ? '.toast' : '.delivery';
      await app.user.click(buttons.find((b) => b.closest(wanted))!);
      await screen.findByText('That could not be done.');
      expect(pane().queryByRole('textbox', { name: /Your reply|Written by AI/ })).toBeNull();
      expect(named(app.engine, 'discard_unsent')).toHaveLength(0);
    },
  );

  it('has a new mail in its form even if discarding the copy is never answered', async () => {
    const engine = fakeEngine({ modules: ['mail'] });
    await write(await inMail({}, 1440, engine), TO, 'Plans', 'See you');
    document.body.innerHTML = '';
    const app = await inMail({}, 1440, engine);
    await app.user.click(screen.getByRole('button', { name: 'All mail' }));
    await open(app, /Plans/);
    await app.user.click(await pane().findByRole('button', { name: 'Undo' }));
    await waitFor(() => expect(form()).toEqual([TO, 'Plans', 'See you']));
  });

  it('brings a new mail back from its conversation after a reload', async () => {
    const engine = fakeEngine({ modules: ['mail'] });
    await write(await inMail({}, 1440, engine), TO, 'Plans', 'See you');
    document.body.innerHTML = '';
    const app = await inMail({}, 1440, engine);
    await app.user.click(screen.getByRole('button', { name: 'All mail' }));
    await open(app, /Plans/);
    expect(pane().queryByRole('button', { name: 'Reply' })).toBeNull();
    await app.user.click(await pane().findByRole('button', { name: 'Undo' }));
    await waitFor(() => expect(form()).toEqual([TO, 'Plans', 'See you']));
    expect(app.engine.mail.threads.map((t) => t.subject)).not.toContain('Plans');
  });

  it('says why a mail is queued, without a spinner', async () => {
    const t = interview();
    t.messages[1]!.delivery = { state: 'queued', reason: 'Waiting for the internet.' };
    const app = await inMail({ mail: { threads: [t] } });
    await open(app, /Interview on Tuesday/);
    await pane().findByText('Waiting for the internet.');
    expect(dialog().querySelector('.spin')).toBeNull();
  });

  it('never says that a mail was not sent when nobody can tell', async () => {
    const t = interview();
    const reason = 'This may not have been sent. Check Sent in Gmail.';
    t.messages[1]!.delivery = { state: 'failed', reason };
    const app = await inMail({ mail: { threads: [t] } });
    await app.user.click(row(/Interview on Tuesday/));
    const said = await pane().findByText(reason);
    expect(said.textContent).toBe(reason);
  });

  it('offers to try again or discard what was not sent', async () => {
    const t = interview();
    t.messages[1]!.delivery = { state: 'failed', reason: 'Google refused the address.' };
    const app = await inMail({ mail: { threads: [t] } });
    await open(app, /Interview on Tuesday/);
    await pane().findByText('Not sent. Google refused the address.');
    await app.user.click(pane().getByRole('button', { name: 'Try again' }));
    await pane().findByText('Sending');
    expect(named(app.engine, 'send_again')).toEqual([{ id: 'b' }]);
  });

  it('archives with E and moves back', async () => {
    const app = await inMail();
    await open(app);
    await pane().findByText('Hello, this is Ada Vale.');
    await app.user.keyboard('e');
    await waitFor(() => expect(named(app.engine, 'archive')).toEqual([{ ids: ['m1'] }]));
  });

  it('is not offered while signed out', async () => {
    const app = await inMail({
      mail: { mailbox: { status: { state: 'signed_out', reason: 'Signed out.' } } },
    });
    await open(app);
    await pane().findByText('Hello, this is Ada Vale.');
    expect(pane().queryByRole('button', { name: 'Reply' })).toBeNull();
    expect(dialog().textContent).toContain('Sign in to Google again to send.');
  });
});

describe('the Google account panel', () => {
  async function panel(options: FakeOptions = {}, width = 1440) {
    const app = await renderApp({ modules: ['mail'], ...options }, width);
    if (width < 700) {
      await app.user.click(within(places()).getByRole('button', { name: 'More' }));
      await app.user.click(screen.getByRole('menuitem', { name: 'Settings' }));
    } else await app.user.click(screen.getByRole('button', { name: 'Settings' }));
    await app.user.click(pane().getByRole('button', { name: 'Mail' }));
    await app.user.click(pane().getByRole('button', { name: /^Google account/ }));
    return app;
  }
  const disconnected = {
    mailbox: { status: { state: 'disconnected' as const, reason: null }, address: null },
  };

  it('takes the client file, never showing it, and says why one is refused', async () => {
    const app = await panel({ mail: disconnected });
    const field = pane().getByLabelText('Client file');
    await app.user.upload(field, new File(['{"web":1}'], 'c.json', { type: 'application/json' }));
    await pane().findByText(/Create a Desktop app client/);
    await app.user.upload(
      field,
      new File(['{"installed":1}'], 'c.json', { type: 'application/json' }),
    );
    await pane().findByText(/Finish signing in to Google/);
    expect(dialog().textContent).not.toContain('installed');
    await app.user.click(pane().getByRole('button', { name: 'Cancel' }));
    await pane().findByRole('button', { name: 'Choose client file' });
  });

  it('confirms what disconnecting deletes', async () => {
    const app = await panel();
    expect(pane().getByText(ME)).toBeTruthy();
    await app.user.click(pane().getByRole('button', { name: 'Disconnect' }));
    expect(screen.getByText(/Files you saved stay in Documents/)).toBeTruthy();
    expect(named(app.engine, 'disconnect')).toHaveLength(0);
    const yes = screen.getAllByRole('button', { name: 'Disconnect' }).at(-1)!;
    await app.user.click(yes);
    await waitFor(() => expect(named(app.engine, 'disconnect')).toHaveLength(1));
  });

  it('says why connecting failed, there and in the list', async () => {
    const status = { state: 'disconnected', reason: 'Signing in took too long.' } as const;
    const app = await panel({ mail: { mailbox: { status, address: null } } });
    expect(pane().getByRole('alert').textContent).toBe('Signing in took too long.');
    await app.user.click(pane().getByRole('button', { name: 'Done' }));
    await app.user.click(within(places()).getByRole('button', { name: /^Mail/ }));
    expect(screen.getByText('Signing in took too long.')).toBeTruthy();
  });

  it('says to connect on the Mac from a phone', async () => {
    await panel({ mail: disconnected, device: PHONE }, 390);
    expect(pane().getByText(/Connect a Google account on your Mac/)).toBeTruthy();
    expect(pane().queryByRole('button', { name: 'Choose client file' })).toBeNull();
  });
});

describe('saving a file', () => {
  const withFile = () => {
    const t = mailThread('f', 'Jo Weld', 'The plan');
    t.messages[0]!.files = [mailFile({ name: 'plan.pdf' })];
    return { threads: [t], bytes: 'abcdefgh', part: 3 };
  };
  async function save(app: App) {
    await open(app, /The plan/);
    await app.user.click(await screen.findByRole('button', { name: 'Save plan.pdf' }));
  }

  it('is the engine’s own work on its Mac', async () => {
    const app = await inMail({ mail: withFile() });
    await save(app);
    await pane().findByText('Saved to Documents/Talaria as plan.pdf.');
    expect(named(app.engine, 'file_save')).toEqual([{ message: 'f-a', file: 'f1' }]);
  });

  it('comes to a browser in parts and is downloaded', async () => {
    const blobs: Blob[] = [];
    URL.createObjectURL = (blob) => {
      blobs.push(blob as Blob);
      return 'blob:x';
    };
    URL.revokeObjectURL = () => {};
    const click = vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(() => {});
    const app = await inMail({ mail: withFile(), device: { ...PHONE, platform: 'web' } });
    await save(app);
    await pane().findByText('Saved to your downloads as plan.pdf.');
    expect(click).toHaveBeenCalledOnce();
    expect(blobs[0]!.size).toBe(8);
    expect(blobs[0]!.type).toBe('application/octet-stream');
  });

  it('is handed to Android a part at a time', async () => {
    const chunks: string[] = [];
    window.TalariaAndroid = {
      saveStart: () => 'h',
      saveState: () => 'ready',
      saveChunk: (_, data) => {
        chunks.push(atob(data));
        return true;
      },
      saveEnd: () => 'Saved to Documents/Talaria as plan.pdf.',
    };
    const app = await inMail({ mail: withFile(), device: PHONE }, 390);
    await save(app);
    await pane().findByText('Saved to Documents/Talaria as plan.pdf.');
    expect(chunks).toEqual(['abc', 'def', 'gh']);
  });

  it('says when the phone could not write it, and takes the piece away', async () => {
    const cancel = vi.fn();
    window.TalariaAndroid = {
      saveStart: () => 'h',
      saveState: () => 'ready',
      saveChunk: () => false,
      saveEnd: () => '',
      saveCancel: cancel,
    };
    const app = await inMail({ mail: withFile(), device: PHONE }, 390);
    await save(app);
    await pane().findByText('The file could not be written.');
    expect(cancel).toHaveBeenCalledWith('h');
  });
});
