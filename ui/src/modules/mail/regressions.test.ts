/** What a tester found: each case here once went wrong. */
import { fireEvent, screen, waitFor, within } from '@testing-library/svelte';
import { afterAll, afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { type FakeOptions, fakeEngine } from '../../test/fake-engine';
import { ME, mailMessage, mailThread, person } from '../../test/fake-mail';
import { changes, mailRow, places, renderApp, settle } from '../../test/render';
import { drawing, KEY, recover, settle as settled } from './safety';

afterEach(() => vi.restoreAllMocks());

type App = Awaited<ReturnType<typeof renderApp>>;

async function inMail(options: FakeOptions = {}, width = 1440, engine = fakeEngine(options)) {
  const app = await renderApp({ modules: ['mail'], ...options }, width, engine);
  await app.user.click(within(places()).getByRole('button', { name: /^Mail/ }));
  return app;
}
/** The form of a new mail is a dialog; an open mail stands in the screen. */
const dialog = () =>
  screen.queryByRole('dialog') ?? screen.getByRole('region', { name: 'Open mail' });
const pane = () => within(dialog());
const closed = () =>
  waitFor(() => {
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(screen.queryByRole('region', { name: 'Open mail' })).toBeNull();
  });
const named = (app: App, name: string) =>
  changes(app.engine).filter((c) => (c.params as { name: string }).name === name);
const button = (name: string) => pane().getByRole('button', { name });
const box = () =>
  pane().getByRole('textbox', { name: /Your reply|Written by AI/ }) as HTMLTextAreaElement;
async function open(app: App, name = /Lunch on Friday/) {
  await app.user.click(mailRow(name));
  await screen.findByRole('region', { name: 'Open mail' });
}
async function startReply(app: App) {
  await open(app);
  await app.user.click(await screen.findByRole('button', { name: 'Reply' }));
}
async function reopen(app: App, name?: RegExp) {
  await app.user.click(button('Close'));
  await closed();
  await settle();
  await open(app, name);
}

describe('Return never sends', () => {
  it('leaves a reply that is reopened in its box, with the caret at its end', async () => {
    const app = await inMail();
    await startReply(app);
    await app.user.type(box(), 'Half a sent');
    await reopen(app);
    await waitFor(() => expect(document.activeElement).toBe(box()));
    expect(box().selectionStart).toBe('Half a sent'.length);
    await app.user.keyboard('{Enter}');
    await settle();
    expect(named(app, 'reply')).toHaveLength(0);
    // Out of the field, Return still sends nothing.
    await app.user.keyboard('{Escape}{Enter}');
    expect(named(app, 'reply')).toHaveLength(0);
  });

  it('does not send an AI reply nobody has read', async () => {
    const app = await inMail({ mailAi: true });
    app.engine.wrote('m1', 'Words from AI.');
    await open(app);
    await pane().findByText('Written by AI. Edit anything.');
    await settle();
    await app.user.keyboard('{Escape}');
    await app.user.keyboard('{Enter}');
    expect(named(app, 'reply')).toHaveLength(0);
  });

  it('sends on ⌘Return, and on Return on the button the user went to', async () => {
    const app = await inMail();
    await startReply(app);
    await app.user.type(box(), 'Yes');
    await settle();
    button('Send reply').focus();
    await app.user.keyboard('{Enter}');
    await waitFor(() => expect(named(app, 'reply')).toHaveLength(1));
  });

  it('keeps a reopened new mail unsent too', async () => {
    const app = await inMail();
    await app.user.click(screen.getByRole('button', { name: 'Write a mail' }));
    await app.user.type(pane().getByRole('textbox', { name: 'To' }), 'a@example.com');
    await app.user.type(pane().getByRole('textbox', { name: 'Message' }), 'Half');
    await app.user.click(button('Close'));
    await closed();
    await settle();
    await app.user.click(screen.getByRole('button', { name: 'Write a mail' }));
    const message = () => pane().getByRole('textbox', { name: 'Message' }) as HTMLTextAreaElement;
    await waitFor(() => expect(document.activeElement).toBe(message()));
    expect(message().selectionStart).toBe(4);
    await app.user.keyboard('{Escape}{Enter}');
    await settle();
    expect(named(app, 'send')).toHaveLength(0);
  });
});

describe('what the user typed is never lost', () => {
  /** Everything the user can still get at: what is in the box, and behind the swap. */
  async function reachable(app: App) {
    const seen = [box().value];
    const swap = () => pane().queryByRole('button', { name: /^Use / });
    const first = swap();
    if (first) {
      await app.user.click(first);
      seen.push(box().value);
      const back = swap();
      if (back) await app.user.click(back);
    }
    return seen.join('\n');
  }

  it('keeps an edit of the AI reply over another, when there are own words too', async () => {
    const app = await inMail({ mailAi: true });
    await startReply(app);
    await app.user.type(box(), 'own words');
    await app.user.click(button('Write with AI'));
    app.engine.wrote('m1', 'First.');
    await waitFor(() => expect(box().value).toBe('First.'));
    await app.user.type(box(), ' edited');
    await app.user.click(button('Write again'));
    app.engine.wrote('m1', 'Second.');
    await waitFor(() => expect(box().value).toBe('Second.'));
    const all = await reachable(app);
    expect(all).toContain('First. edited');
    expect(all).toContain('own words');
  });

  // Random runs of everything that can be done, each word typed looked for afterwards.
  it.each([1, 2, 3, 4, 5, 6, 7, 8])(
    'over any order of things, run %i',
    async (seed) => {
      let state = seed * 2654435761;
      const random = (n: number) => {
        state = (Math.imul(state, 1103515245) + 12345) >>> 0;
        return (state >>> 16) % n;
      };
      const app = await inMail({ mailAi: true });
      await startReply(app);
      const typed: string[] = [];
      const done: string[] = [];
      let drafts = 0;
      const busy = () => !!pane().queryByRole('button', { name: 'Stop' });
      for (let step = 0; step < 12; step++) {
        const what = random(5);
        if (what === 0 || step === 0) {
          const word = `w${step}x`;
          typed.push(word);
          done.push(`type ${word}`);
          await app.user.type(box(), ` ${word}`);
        } else if (what === 1 && !busy()) {
          done.push('write');
          await app.user.click(
            pane().getByRole('button', { name: /^(Write with AI|Write again)$/ }),
          );
          await waitFor(() => expect(busy()).toBe(true));
        } else if (what === 2 && busy()) {
          done.push('stop');
          await app.user.click(button('Stop'));
          await waitFor(() => expect(busy()).toBe(false));
        } else if (what === 3) {
          done.push('arrives');
          app.engine.wrote('m1', `ai${++drafts}.`);
          await waitFor(() => expect(busy()).toBe(false));
          await new Promise((r) => setTimeout(r, 20));
        } else {
          const swap = pane().queryByRole('button', { name: /^Use / });
          if (!swap) continue;
          done.push('swap');
          await app.user.click(swap);
        }
        if (busy()) continue;
        const all = await reachable(app);
        for (const word of typed) expect(all, done.join(', ')).toContain(word);
      }
    },
    30_000,
  );
});

describe('a refusal is seen', () => {
  it.each([1440, 390])('brings the reply field and why into view at %i', async (width) => {
    const app = await inMail({}, width);
    await startReply(app);
    const shown: Element[] = [];
    vi.spyOn(Element.prototype, 'scrollIntoView').mockImplementation(function (this: Element) {
      shown.push(this);
    });
    await settle();
    await app.user.click(button('Send reply'));
    const why = await pane().findByText('Write a reply before sending.');
    expect(why.previousElementSibling).toBe(box());
    await waitFor(() => expect(shown).toContain(why));
  });

  it('puts the address error under To', async () => {
    const app = await inMail();
    await app.user.click(screen.getByRole('button', { name: 'Write a mail' }));
    await app.user.type(pane().getByRole('textbox', { name: 'To' }), 'nobody');
    await app.user.type(pane().getByRole('textbox', { name: 'Message' }), 'Hi');
    await settle();
    await app.user.click(button('Send'));
    const why = await pane().findByText('Enter a full email address.');
    expect(why.previousElementSibling).toBe(pane().getByRole('textbox', { name: 'To' }));
    expect(pane().getAllByRole('alert')).toHaveLength(1);
  });
});

const own = (delivery: 'held' | 'failed') => {
  const t = mailThread('local-9', 'Sam Quill', 'My plans');
  t.messages = [
    mailMessage({
      id: 'local-9',
      from: person('Sam Quill', ME),
      to: [person('Ada Vale')],
      mine: true,
      text: 'Words',
      delivery: delivery === 'held' ? { state: 'held' } : { state: 'failed', reason: 'Refused.' },
    }),
  ];
  t.inInbox = true;
  t.unread = false;
  return t;
};

describe('a new mail of one’s own that did not go', () => {
  it.each([
    ['held', 'Send'],
    ['failed', 'Try again'],
  ] as const)('offers only what can be done when %s', async (delivery, again) => {
    const app = await inMail({ mail: { threads: [own(delivery)] } });
    await open(app, /My plans/);
    await pane().findByRole('button', { name: 'Edit' });
    const offered = [...dialog().querySelectorAll('.f-mail button:not(.msghead), .f-foot button')]
      .map((b) => b.textContent?.trim())
      .filter((t) => t && !/^You/.test(t));
    expect(offered).toEqual([again, 'Edit', 'Discard']);
    await app.user.keyboard('e');
    expect(named(app, 'archive')).toHaveLength(0);
  });

  it('closes once discarded', async () => {
    const app = await inMail({ mail: { threads: [own('failed')] } });
    await open(app, /My plans/);
    await app.user.click(await pane().findByRole('button', { name: 'Discard' }));
    await closed();
  });

  it('moves to the next once discarded', async () => {
    const next = await inMail({
      mail: { threads: [own('held'), mailThread('m2', 'Ben Orr', 'Draft contract')] },
    });
    await open(next, /My plans/);
    await next.user.click(await pane().findByRole('button', { name: 'Discard' }));
    await pane().findByRole('heading', { name: 'Draft contract' });
  });

  it('opens from what is waiting on Home without starting a reply', async () => {
    const t = mailThread('m1', 'Ada Vale', 'Lunch on Friday?');
    t.messages.push({ ...own('failed').messages[0]!, id: 'local-3' });
    const app = await renderApp({ modules: ['mail'], mail: { threads: [t] } });
    const waiting = within(screen.getByRole('region', { name: 'Waiting for you' }));
    await app.user.click(waiting.getByRole('button', { name: 'Open: Lunch on Friday?' }));
    await pane().findByText('Not sent. Refused.');
    expect(pane().queryByRole('textbox', { name: /Your reply|Written by AI/ })).toBeNull();
  });
});

describe('focus', () => {
  async function settings(app: App) {
    await app.user.click(screen.getByRole('button', { name: 'Settings' }));
    await app.user.click(pane().getByRole('button', { name: 'Mail' }));
    await app.user.click(pane().getByRole('button', { name: /^Google account/ }));
  }

  it('stays in the Google panel after disconnecting and after cancelling', async () => {
    const app = await renderApp({ modules: ['mail'] });
    await settings(app);
    await app.user.click(button('Disconnect'));
    await settle();
    await app.user.click(screen.getAllByRole('button', { name: 'Disconnect' }).at(-1)!);
    const choose = await screen.findByRole('button', { name: 'Choose client file' });
    await waitFor(() => expect(document.activeElement).toBe(choose));
    await app.user.upload(
      screen.getByLabelText('Client file'),
      new File(['{"installed":1}'], 'c.json'),
    );
    await app.user.click(await screen.findByRole('button', { name: 'Cancel' }));
    await waitFor(() =>
      expect(document.activeElement).toBe(
        screen.getByRole('button', { name: 'Choose client file' }),
      ),
    );
  });
});

describe('the question about a link', () => {
  it.each(['Cancel', 'Escape'])('gives focus back to the link after %s', async (how) => {
    const t = mailThread('h1', 'Ivy Lane', 'Designed');
    t.messages[0]!.html = '<body><a href="https://evil.example/">bank.example</a></body>';
    const app = await inMail({ mail: { threads: [t] } });
    await open(app, /Designed/);
    const root = () => dialog().querySelector<HTMLElement>('.mailframe')!.shadowRoot!;
    await waitFor(() => expect(root().querySelector('a')).toBeTruthy());
    const link = root().querySelector('a')!;
    // As in a browser that does not focus what is clicked.
    fireEvent.click(link);
    await screen.findByText('This link goes to evil.example');
    await settle();
    if (how === 'Cancel') await app.user.click(screen.getByRole('button', { name: 'Cancel' }));
    else await app.user.keyboard('{Escape}');
    await waitFor(() => expect(screen.queryByText('This link goes to evil.example')).toBeNull());
    await waitFor(() => expect(root().activeElement).toBe(link));
  });
});

describe('a mail that stopped Talaria', () => {
  const LINE = 'This mail is shown as plain text because its design made Talaria stop.';
  const designed = () => {
    const t = mailThread('h1', 'Ivy Lane', 'Designed');
    t.messages[0]!.html = '<body><p>Its design</p></body>';
    t.messages[0]!.text = 'Its plain words';
    return t;
  };
  const stored = () => JSON.parse(localStorage.getItem(KEY) ?? '{}') as Record<string, string[]>;
  const drawn = () =>
    dialog().querySelector<HTMLElement>('.mailframe')?.shadowRoot?.textContent ?? '';
  /** Opened with frames that never come, as when drawing froze, and then started again. */
  async function freeze() {
    vi.spyOn(window, 'requestAnimationFrame').mockReturnValue(0);
    const app = await inMail({ mail: { threads: [designed()] } });
    await open(app, /Designed/);
    await waitFor(() => expect(drawn()).toContain('Its design'));
    vi.restoreAllMocks();
    app.view.unmount();
    recover();
  }
  async function look(options: FakeOptions = {}) {
    const app = await inMail({ mail: { threads: [designed()] }, ...options });
    await open(app, /Designed/);
    return app;
  }

  beforeEach(() => {
    localStorage.clear();
    settled.ms = 300;
  });
  afterAll(() => {
    settled.ms = 10_000;
  });

  it('is forgotten once drawn', async () => {
    await look();
    await waitFor(() => expect(drawn()).toContain('Its design'));
    await waitFor(() => expect(stored().drawing).toEqual([]));
    expect(stored().once).toEqual([]);
    expect(stored().stopped).toEqual([]);
  });

  it('stays noted until well after the second frame', async () => {
    const frames: FrameRequestCallback[] = [];
    vi.spyOn(window, 'requestAnimationFrame').mockImplementation((run) => frames.push(run));
    await look();
    await waitFor(() => expect(drawn()).toContain('Its design'));
    for (let i = 0; i < 50 && frames.length; i++) frames.shift()!(0);
    expect(stored().drawing).toEqual(['h1-a']);
    await waitFor(() => expect(stored().drawing).toEqual([]), { timeout: 2000 });
  });

  it('is given one more chance, and after two is shown as plain text', async () => {
    await freeze();
    expect(stored().once).toEqual(['h1-a']);
    await freeze();
    expect(stored().stopped).toEqual(['h1-a']);
    const app = await look();
    await pane().findByText(LINE);
    expect(pane().getByText('Its plain words', { selector: '.plain' })).toBeTruthy();
    expect(drawn()).toBe('');
    await app.user.click(button('Show the design'));
    await waitFor(() => expect(drawn()).toContain('Its design'));
    expect(pane().queryByText(LINE)).toBeNull();
  });

  it('keeps nothing but ids, fifty at most, and none once disconnected', async () => {
    for (let i = 0; i < 70; i++) {
      drawing(`m${i}`);
      recover();
    }
    expect(stored().once).toHaveLength(50);
    expect(
      Object.values(stored())
        .flat()
        .every((id) => /^m\d+$/.test(id)),
    ).toBe(true);
    await inMail({
      mail: { mailbox: { address: null, status: { state: 'disconnected', reason: null } } },
    });
    expect(localStorage.getItem(KEY)).toBeNull();
  });
});

describe('a finger on a mail while it is drawn again', () => {
  const html = (words: string) =>
    `<body><p>${words}</p><a href="https://example.com/">Go</a></body>`;

  it('keeps what is under it until it lifts, and keeps focus', async () => {
    const t = mailThread('h1', 'Ivy Lane', 'Designed');
    t.messages[0]!.html = html('Before');
    const app = await inMail({ mail: { threads: [t] } });
    await open(app, /Designed/);
    const root = () => dialog().querySelector<HTMLElement>('.mailframe')!.shadowRoot!;
    await waitFor(() => expect(root().textContent).toContain('Before'));
    root().querySelector('a')!.focus();
    const paragraph = root().querySelector('p')!;
    const touch = (type: string, count: number) =>
      window.dispatchEvent(Object.assign(new Event(type), { touches: { length: count } }));
    touch('touchstart', 1);
    app.engine.mail.thread('h1').messages[0]!.html = html('After');
    app.engine.changed();
    await new Promise((r) => setTimeout(r, 40));
    expect(paragraph.isConnected).toBe(true);
    touch('touchend', 0);
    await waitFor(() => expect(root().textContent).toContain('After'));
    expect(root().activeElement?.getAttribute('href')).toBe('https://example.com/');
  });
});
