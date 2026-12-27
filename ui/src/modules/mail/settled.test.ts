/** What was dealt with stays dealt with: sent, archived, dropped, or written and not yet sent. */
import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { type FakeOptions, fakeEngine, PHONE } from '../../test/fake-engine';
import { fakeFolders } from '../../test/fake-folders';
import { type FakeMail, type FakeRecord, mailThread } from '../../test/fake-mail';
import { changes, mailRow, places, renderApp, settle } from '../../test/render';
import rowStyles from './Row.svelte?raw';

afterEach(() => vi.unstubAllGlobals());

const threads = () => [
  mailThread('m1', 'Ada Vale', 'Lunch on Friday?'),
  mailThread('m2', 'Ben Orr', 'Draft contract'),
];

async function inMail(
  options: FakeOptions = {},
  width = 1440,
  engine = fakeEngine({ modules: ['mail'], ...options }),
) {
  const app = await renderApp({}, width, engine);
  await app.user.click(within(places()).getByRole('button', { name: /^Mail/ }));
  return app;
}
const open = () => screen.getByRole('region', { name: 'Open mail' });
const acts = (engine: ReturnType<typeof fakeEngine>, name: string) =>
  changes(engine)
    .map((c) => c.params as unknown as { name: string; input: unknown })
    .filter((p) => p.name === name)
    .map((p) => p.input);

describe('a reply that was sent', () => {
  const written = async () => {
    const app = await inMail({ mailAi: true, mail: { threads: threads() } });
    await app.user.click(mailRow(/Lunch on Friday/));
    await app.user.click(await within(open()).findByRole('button', { name: 'Reply' }));
    await app.user.click(await within(open()).findByRole('button', { name: 'Write with AI' }));
    app.engine.wrote('m1', 'Friday is lovely.', 'warm');
    const field = () =>
      within(open()).getByRole('textbox', { name: /reply|Written by AI/i }) as HTMLTextAreaElement;
    await waitFor(() => expect(field().value).toBe('Friday is lovely.'));
    await settle();
    await app.user.click(within(open()).getByRole('button', { name: 'Send reply' }));
    await waitFor(() => expect(acts(app.engine, 'reply')).toHaveLength(1));
    return { ...app, field };
  };
  const gone = (app: Awaited<ReturnType<typeof written>>) => {
    const mine = app.engine.mail.thread('m1').messages.at(-1)!;
    mine.delivery = { state: 'sent' };
    app.engine.changed();
  };
  const reopen = async (engine: ReturnType<typeof fakeEngine>) => {
    cleanup();
    const app = await inMail({}, 1440, engine);
    await app.user.click(mailRow(/Lunch on Friday/));
    await within(open()).findByRole('button', { name: 'Reply' });
    return app;
  };

  it('is gone from the box, also after a reload and on another device', async () => {
    const app = await written();
    gone(app);
    await waitFor(() => expect(within(open()).queryByText('Waiting to send.')).toBeNull());
    const again = await reopen(app.engine);
    expect(within(open()).queryByRole('textbox', { name: /Your reply|Written by AI/ })).toBeNull();
    await again.user.click(within(open()).getByRole('button', { name: 'Reply' }));
    const field = within(open()).getByRole('textbox', { name: /Your reply|Written by AI/ });
    expect((field as HTMLTextAreaElement).value).toBe('');
  });

  it('can be written by AI again for a second reply', async () => {
    const app = await written();
    gone(app);
    await settle();
    await app.user.click(await within(open()).findByRole('button', { name: 'Reply' }));
    await app.user.click(within(open()).getByRole('button', { name: /^Write/ }));
    app.engine.wrote('m1', 'One more thing.', 'warm');
    await waitFor(() => expect(app.field().value).toBe('One more thing.'));
  });
});

describe('a new mail being written', () => {
  it('survives a reload, and is forgotten once sent', async () => {
    const app = await inMail({ mail: { threads: threads() } });
    const write = async (on: typeof app) =>
      on.user.click(screen.getByRole('button', { name: 'Write a mail' }));
    const form = () =>
      ['To', 'Subject', 'Message'].map(
        (name) =>
          (within(screen.getByRole('dialog')).getByRole('textbox', { name }) as HTMLInputElement)
            .value,
      );
    await write(app);
    await app.user.type(
      within(screen.getByRole('dialog')).getByRole('textbox', { name: 'To' }),
      'a@example.com',
    );
    await app.user.type(
      within(screen.getByRole('dialog')).getByRole('textbox', { name: 'Message' }),
      'Half a thought',
    );
    cleanup();
    const again = await inMail({}, 1440, app.engine);
    await write(again);
    expect(form()).toEqual(['a@example.com', '', 'Half a thought']);
    await settle();
    await again.user.click(
      within(screen.getByRole('dialog')).getByRole('button', { name: 'Send' }),
    );
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    cleanup();
    const third = await inMail({}, 1440, app.engine);
    await write(third);
    expect(form()).toEqual(['', '', '']);
  });
});

const records: Record<string, FakeRecord> = {
  m1: { section: 'banking/statements', headline: 'Statement ready' },
  m2: { section: 'banking/statements', headline: 'Old statement' },
  m3: { section: 'banking/payments', headline: 'Electricity paid', amount: '₹2,140' },
  m4: { section: 'jobs/promotions', headline: 'A sale' },
  m5: { section: 'banking/payments', headline: 'Water paid', amount: '₹300' },
};
const sorted = (): FakeMail => {
  const all = ['m1', 'm2', 'm3', 'm4'].map((id) => mailThread(id, `Sender ${id}`, id));
  all[1]!.inInbox = false;
  // A payment stays though it was archived.
  all.push(mailThread('m5', 'Old Payee', 'm5'));
  all[4]!.inInbox = false;
  return { threads: all, records };
};

describe('what is archived', () => {
  const banking = async () => {
    const app = await inMail({ mail: sorted() });
    await app.user.click(
      within(screen.getByRole('navigation', { name: 'Mail places' })).getByRole('button', {
        name: /^Banking/,
      }),
    );
    await screen.findByRole('heading', { level: 2, name: 'Banking' });
    return app;
  };

  it('waits behind a quiet row in a folder, until asked for', async () => {
    const app = await banking();
    await screen.findByText('Statement ready');
    expect(screen.queryByText('Old statement')).toBeNull();
    await app.user.click(screen.getByRole('button', { name: 'Show 1 archived' }));
    await screen.findByText('Old statement');
    await app.user.click(screen.getByRole('button', { name: 'Hide archived' }));
    await waitFor(() => expect(screen.queryByText('Old statement')).toBeNull());
  });

  it('never leaves payments, where Archive is only in the menu', async () => {
    const app = await banking();
    await waitFor(() => expect(mailRow(/Sender m3/)).toBeTruthy());
    const row = mailRow(/Sender m3/).closest<HTMLElement>('.f-row')!;
    expect(within(row).queryByRole('button', { name: 'Archive' })).toBeNull();
    await app.user.click(mailRow(/Sender m3/));
    expect(within(open()).queryByRole('button', { name: 'Archive' })).toBeNull();
    await app.user.click(within(open()).getByRole('button', { name: 'More actions' }));
    expect(await screen.findByRole('menuitem', { name: 'Archive' })).toBeTruthy();
    expect(mailRow(/Old Payee/)).toBeTruthy();
  });
});

describe('a phone', () => {
  it('can have a mail read again that AI could not read', async () => {
    const mail = { threads: threads(), records: { m1: { section: null, unreadable: true } } };
    const app = await inMail({ device: PHONE, mail }, 390);
    await app.user.click(mailRow(/Lunch on Friday/));
    await app.user.click(await within(open()).findByRole('button', { name: 'Read again' }));
    await waitFor(() => expect(acts(app.engine, 'read_again')).toEqual([{ id: 'm1' }]));
  });
});

describe('a drop that speaks against a company', () => {
  it('offers to ignore it in the panel and in the message', async () => {
    const mail = {
      threads: threads(),
      records: {
        m1: {
          section: 'jobs/to-do',
          headline: 'A test',
          need: { why: 'job', say: 'Take it' },
          offerIgnore: 'Vale Works',
        },
      },
    };
    const app = await inMail({ mail });
    await app.user.click(mailRow(/A test/));
    await app.user.click(await within(open()).findByRole('button', { name: 'Not doing it' }));
    await app.user.click(within(open()).getByRole('button', { name: 'Not real' }));
    const offers = await screen.findAllByRole('button', { name: 'Ignore Vale Works' });
    expect(offers.some((b) => b.closest('.toasts'))).toBe(true);
    expect(offers.some((b) => b.closest('.f-panel'))).toBe(true);
    await settle();
    await app.user.click(offers.find((b) => b.closest('.toasts'))!);
    await waitFor(() => expect(acts(app.engine, 'ignore')).toEqual([{ company: 'Vale Works' }]));
  });
});

describe('a wide designed mail', () => {
  it('is made smaller after the frame, so that it does not set itself off again', async () => {
    let resized = () => {};
    vi.stubGlobal(
      'ResizeObserver',
      class {
        constructor(run: () => void) {
          resized = run;
        }
        observe() {}
        unobserve() {}
        disconnect() {}
      },
    );
    const frames: FrameRequestCallback[] = [];
    const thread = mailThread('m1', 'Ada Vale', 'Designed');
    thread.messages[0]!.html = '<p style="width: 900px">Wide</p>';
    const app = await inMail({ mail: { threads: [thread] } });
    await app.user.click(mailRow(/Designed/));
    await waitFor(() =>
      expect(document.querySelector('.mailframe')?.shadowRoot?.textContent).toContain('Wide'),
    );
    const host = document.querySelector<HTMLElement>('.mailframe')!;
    const page = host.shadowRoot!.querySelector<HTMLElement>('mail-html')!;
    Object.defineProperty(host, 'clientWidth', { value: 450, configurable: true });
    Object.defineProperty(page, 'scrollWidth', { value: 900, configurable: true });
    vi.stubGlobal('requestAnimationFrame', (run: FrameRequestCallback) => frames.push(run));
    resized();
    // Changing the size from inside the observer is what loops.
    expect(page.style.zoom ?? '').toBe('');
    fireEvent(window, new Event('noop'));
    for (const run of frames.splice(0)) run(0);
    expect(page.style.width).toBe('900px');
  });
});

describe('the first run', () => {
  it('says how far the check with Gmail is, how long it takes, and that Mail can be used', async () => {
    const fake = fakeFolders({
      checking: { checked: 430, total: 1200, minutesLeft: 50 },
      left: 1200,
    });
    const app = await renderApp({}, 1440, fake.engine);
    await app.user.click(within(places()).getByRole('button', { name: /^Mail/ }));
    const progress = await screen.findByRole('region', { name: 'Progress' });
    expect(progress.textContent).toContain('Checking 1,200 mails with Gmail, 430 done');
    expect(progress.textContent).toContain('About 50 minutes left');
    expect(progress.textContent).toContain('You can use Mail meanwhile');
  });
});

describe('a narrow row', () => {
  it('leaves out a detail of which too little would show', () => {
    expect(rowStyles).toMatch(/\.f-rest\)\s*\{[^}]*flex:\s*1 1 12ch/);
  });
});

describe('a payment’s row', () => {
  it('says who was paid and how much, never the start of the mail', async () => {
    const app = await inMail({ mail: sorted() });
    await app.user.click(
      within(screen.getByRole('navigation', { name: 'Mail places' })).getByRole('button', {
        name: /^Banking/,
      }),
    );
    await waitFor(() => expect(mailRow(/Sender m3/)).toBeTruthy());
    expect(mailRow(/Sender m3/).textContent).toContain('₹2,140');
    expect(mailRow(/Sender m3/).textContent).not.toContain('Hello, this is');
  });
});

describe('what AI has not read yet', () => {
  it('stands apart, quietly, and is gone when nothing waits', async () => {
    const all = ['a', 'b', 'c', 'd', 'e', 'f', 'g'].map((id) =>
      mailThread(id, `Sender ${id}`, `Subject ${id}`),
    );
    const ids = all.slice(1).map((t) => t.id);
    const app = await inMail({ mail: { threads: all, unreadYet: { ids, waiting: 768 } } });
    const group = screen.getByRole('region', { name: 'Still being read' });
    expect(group.textContent).toContain('Still being read, 768 to go');
    expect(within(group).queryAllByRole('button')).toEqual([]);
    expect(group.querySelectorAll('.f-row')).toHaveLength(5);
    expect(group.textContent).toContain('Subject b');
    expect(
      screen.getByRole('region', { name: 'Not sure where this goes' }).textContent,
    ).not.toContain('Subject b');
    cleanup();
    await inMail(
      { mail: { threads: all } },
      1440,
      fakeEngine({ modules: ['mail'], mail: { threads: all } }),
    );
    expect(screen.queryByRole('region', { name: 'Still being read' })).toBeNull();
    expect(app.engine.calls.length).toBeGreaterThan(0);
  });
});
