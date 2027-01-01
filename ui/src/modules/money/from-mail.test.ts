/** Statements from Mail, as the user sees and presses it. */
import { screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { type FakeOptions, fakeEngine } from '../../test/fake-engine';
import { dialog, places, renderApp, settle } from '../../test/render';

type App = Awaited<ReturnType<typeof renderApp>>;
const text = (el: Element) => el.textContent?.replace(/\s+/g, ' ') ?? '';
const acts = (app: App, name: string) =>
  app.engine.calls
    .filter((c) => c.method === 'module_act' && (c.params as { name: string }).name === name)
    .map((c) => (c.params as { input: Record<string, unknown> }).input);
const on = (
  found?: 'none' | 'some' | 'many',
  more: { slow?: boolean } & NonNullable<NonNullable<FakeOptions['money']>['mail']> = {},
) => {
  const { slow, ...mail } = more;
  return { money: { slow, mail: { allowed: true, found, ...mail } } };
};

async function open(options: FakeOptions, width = 1440, engine?: ReturnType<typeof fakeEngine>) {
  const app = await renderApp({ modules: ['mail', 'money'], ...options }, width, engine);
  await app.user.click(within(places()).getByRole('button', { name: /^Transactions/ }));
  await waitFor(() =>
    expect(screen.getByRole('radiogroup', { name: 'Transactions' })).toBeTruthy(),
  );
  return app;
}
const settings = () => dialog('Settings');
/** Settings, on Transactions' own subpage for Mail. */
async function subpage(options: FakeOptions, width = 1440, engine?: ReturnType<typeof fakeEngine>) {
  const app = await open(options, width, engine);
  await app.user.click(screen.getByRole('button', { name: 'Accounts, statements and categories' }));
  await app.user.click(
    await within(settings()).findByRole('button', { name: /^Statements from Mail/ }),
  );
  await waitFor(() =>
    expect(
      within(settings()).getByRole('switch', { name: 'Get statements from Mail' }),
    ).toBeTruthy(),
  );
  return app;
}
const master = () =>
  within(settings()).getByRole('switch', { name: 'Get statements from Mail' }) as HTMLButtonElement;
const senderRow = (address: string) =>
  within(settings()).getByText(address).closest<HTMLElement>('.tx-sender')!;
/** Opens a sender's window, as pressing its row does. */
async function openSender(app: App, address: string) {
  await app.user.click(within(senderRow(address)).getByRole('button', { name: /Last / }));
  await waitFor(() => expect(within(dialog(address)).getByText('Latest subject')).toBeTruthy());
  return dialog(address);
}
const picked = (window: HTMLElement) =>
  within(window)
    .getAllByRole('radio')
    .find((r) => r.getAttribute('aria-checked') === 'true')
    ?.textContent?.trim();
const use = (address: string) =>
  within(settings()).getByRole('switch', { name: `Statements from ${address}` });

// What has been seen is kept on the device.
beforeEach(() => localStorage.clear());

describe('the subpage while it is off', () => {
  it('has only the switch and what it does', async () => {
    await subpage({ money: {} });
    expect(master().getAttribute('aria-checked')).toBe('false');
    expect(text(settings())).toContain('Mail hands over the files');
    expect(within(settings()).queryByRole('button', { name: 'Find new senders' })).toBeNull();
    expect(text(settings())).not.toContain('@');
  });

  it('looks for senders once it is turned on', async () => {
    const app = await subpage({ money: { slow: true } });
    await app.user.click(master());
    await waitFor(() => expect(text(settings())).toContain('Searching your mail for new senders'));
    expect(text(settings())).toMatch(/\d s so far/);
    app.engine.money.settle();
    await waitFor(() => expect(senderRow('statements@harbourbank.example')).toBeTruthy());
  });

  it('cannot be turned on while Mail cannot give, and says why', async () => {
    const app = await subpage({ money: {}, noMail: 'Connect a Google account in Mail first.' });
    expect(master().disabled).toBe(true);
    expect(text(settings())).toContain('Connect a Google account in Mail first.');
    await app.user.click(within(settings()).getByRole('button', { name: 'Open Mail’s settings' }));
    await waitFor(() =>
      expect(
        within(settings()).getAllByRole('heading', { name: 'Google account' })[0],
      ).toBeTruthy(),
    );
  });
});

describe('the senders', () => {
  it('says how many statements wait for the user, where fetching looks finished', async () => {
    await subpage(on('some'));
    await waitFor(() =>
      expect(text(settings())).toContain('3 statements wait for you on Transactions.'),
    );
  });

  it('says nothing of waiting where nothing waits', async () => {
    await subpage({ money: { ...on('some').money, stops: [] } });
    await waitFor(() => expect(text(settings())).toContain('Last checked today'));
    expect(text(settings())).not.toContain('wait for you');
  });

  it('shows each in two lines, the address first, and the rest in its window', async () => {
    const app = await subpage(on('some'));
    const row = await waitFor(() => senderRow('cards@harbourbank.example'));
    // The address is what is approved, so no name stands above or over it.
    expect(row.querySelector('b')!.textContent).toBe('cards@harbourbank.example');
    expect(text(row)).toContain('Last statement 2 Dec');
    expect(text(row)).not.toContain('Harbour Cards');
    expect(text(settings())).toContain('To decide (3)');
    expect(text(settings())).toContain('Last checked today 09:00');
    const window = await openSender(app, 'cards@harbourbank.example');
    expect(text(window)).toContain('Harbour Cards');
    expect(text(window)).toContain('24 mails');
    expect(text(window)).toContain('Jan 2024 to Dec 2026');
    expect(text(window)).toContain('Card statement XXXX5310');
    expect(text(window)).toContain('5 of these have only a link, no file.');
    expect(picked(window)).toBe('12 months');
    expect(acts(app, 'mail_sender')).toEqual([]);
  });

  it('turns one on from its window, as far back as is picked there', async () => {
    const app = await subpage(on('some'));
    await waitFor(() => senderRow('cards@harbourbank.example'));
    const window = await openSender(app, 'cards@harbourbank.example');
    await app.user.click(within(window).getByRole('radio', { name: '6 months' }));
    expect(acts(app, 'mail_sender')).toEqual([]);
    await app.user.click(within(window).getByRole('button', { name: 'Turn on' }));
    await waitFor(() =>
      expect(acts(app, 'mail_sender')).toEqual([
        { address: 'cards@harbourbank.example', on: true, back: 'six' },
      ]),
    );
    await waitFor(() => expect(text(settings())).toContain('Approved senders (1)'));
    expect(text(senderRow('cards@harbourbank.example'))).toContain('· 6 months');
  });

  it('lists one found by itself first and marks it New, until it is decided', async () => {
    const app = await subpage(on('some', { arrived: true }));
    const added = 'alerts@quayside.example';
    await waitFor(() => expect(senderRow(added)).toBeTruthy());
    const rows = () => [...settings().querySelectorAll('.tx-sender b')].map((b) => b.textContent);
    expect(rows()[0]).toBe(added);
    expect(within(senderRow(added)).getByText('New')).toBeTruthy();
    // Those that were already waiting to be decided are not new.
    expect(within(senderRow('statements@harbourbank.example')).queryByText('New')).toBeNull();
    expect(acts(app, 'mail_sender')).toEqual([]);
    await app.user.click(use(added));
    await app.user.click(within(dialog('How far back?')).getByRole('button', { name: '3 months' }));
    await waitFor(() => expect(use(added).getAttribute('aria-checked')).toBe('true'));
    expect(within(senderRow(added)).queryByText('New')).toBeNull();
  });

  it('asks how far back before one is turned on, 12 months first', async () => {
    const app = await subpage(on('some'));
    await app.user.click(await waitFor(() => use('statements@harbourbank.example')));
    const far = () => dialog('How far back?');
    const choices = within(far())
      .getAllByRole('button')
      .map((b) => b.textContent?.trim());
    expect(choices).toEqual(['12 months', 'Only new ones', '3 months', '6 months', 'All time']);
    expect(acts(app, 'mail_sender')).toEqual([]);
    expect(use('statements@harbourbank.example').getAttribute('aria-checked')).toBe('false');
    await app.user.click(within(far()).getByRole('button', { name: '12 months' }));
    await waitFor(() =>
      expect(acts(app, 'mail_sender')).toEqual([
        { address: 'statements@harbourbank.example', on: true, back: 'twelve' },
      ]),
    );
    await waitFor(() =>
      expect(use('statements@harbourbank.example').getAttribute('aria-checked')).toBe('true'),
    );
  });

  it('says how far the fetching is, and the time can be changed later', async () => {
    const app = await subpage(on('some'));
    app.engine.money.act('mail_sender', {
      address: 'no-reply@northway.example',
      on: true,
      back: 'three',
    });
    app.engine.changed();
    await waitFor(() => expect(text(settings())).toContain('Fetching, 3 files left'));
    await waitFor(() => expect(text(settings())).toContain('Last checked today 10:20'));
    await settle();
    expect(text(senderRow('no-reply@northway.example'))).toContain('· 3 months');
    const window = await openSender(app, 'no-reply@northway.example');
    expect(picked(window)).toBe('3 months');
    await app.user.click(within(window).getByRole('radio', { name: 'All time' }));
    await waitFor(() =>
      expect(acts(app, 'mail_sender').at(-1)).toMatchObject({ on: true, back: 'all' }),
    );
  });

  it('folds those turned off', async () => {
    const app = await subpage(on('some'));
    await app.user.click(await waitFor(() => use('no-reply@northway.example')));
    await app.user.click(within(dialog('How far back?')).getByRole('button', { name: '3 months' }));
    await waitFor(() =>
      expect(use('no-reply@northway.example').getAttribute('aria-checked')).toBe('true'),
    );
    await settle();
    await app.user.click(use('no-reply@northway.example'));
    await waitFor(() => expect(text(settings())).toContain('Turned off (1)'));
    expect(within(settings()).getByText('no-reply@northway.example').closest('details')?.open).toBe(
      false,
    );
  });

  it('folds those that never send a file, with nothing to press', async () => {
    await subpage(on('many'));
    await waitFor(() => expect(text(settings())).toContain('Only links, no files (1)'));
    const row = senderRow('notice@pay.example');
    expect(text(row)).toContain('links only');
    expect(within(row).queryByRole('switch')).toBeNull();
  });

  it('checks now where one is approved, and searches for new senders', async () => {
    const app = await subpage(on('some'));
    const check = () => within(settings()).queryByRole('button', { name: 'Check now' });
    await waitFor(() => senderRow('cards@harbourbank.example'));
    expect(check()).toBeNull();
    app.engine.money.act('mail_sender', {
      address: 'cards@harbourbank.example',
      on: true,
      back: 'new',
    });
    app.engine.changed();
    await waitFor(() => expect(check()).toBeTruthy());
    await app.user.click(check()!);
    await waitFor(() => expect(acts(app, 'mail_check')).toHaveLength(1));
    await waitFor(() => expect(text(settings())).toContain('Last checked today 10:20'));
    await settle();
    await app.user.click(within(settings()).getByRole('button', { name: 'Find new senders' }));
    await waitFor(() => expect(acts(app, 'mail_find')).toHaveLength(1));
  });

  it('says when none were found', async () => {
    await subpage(on('none'));
    await waitFor(() => expect(text(settings())).toContain('No mails with statements were found.'));
  });

  it('says the trouble and leads to where it is mended', async () => {
    const app = await subpage(on('some', { trouble: 'Sign in to Google again.' }));
    await waitFor(() => expect(text(settings())).toContain('Sign in to Google again.'));
    await app.user.click(within(settings()).getByRole('button', { name: 'Open Mail’s settings' }));
    // Where the account is signed in again.
    await waitFor(() =>
      expect(
        within(settings()).getAllByRole('heading', { name: 'Google account' })[0],
      ).toBeTruthy(),
    );
  });
});

describe('a run, and what can end it', () => {
  /** An engine whose `mail` answer says this besides. */
  function saying(options: FakeOptions, more: () => object) {
    const engine = fakeEngine({ modules: ['mail', 'money'], ...options });
    const send = engine.transport.send;
    engine.transport.send = async (method, params) => {
      const reply = await send(method, params);
      const mail = method === 'module_query' && (params as { name: string }).name === 'mail';
      return mail ? { ...(reply as object), ...more() } : reply;
    };
    return engine;
  }

  it('counts on from how long the engine says it has run, whatever else it rewrites', async () => {
    let checked = 0;
    const options = on('some');
    const engine = saying(options, () => ({
      checking: true,
      checked: `2026-12-26T09:0${checked++ % 10}`,
      run: { at: 7, of: 16, started: '2026-12-26T09:00', seconds: 95 },
    }));
    await subpage(options, 1440, engine);
    await waitFor(() => expect(text(settings())).toContain('Checking sender 7 of 16'));
    expect(text(settings())).toMatch(/1 min 3[5-7] s so far/);
  });

  it('stops counting where the Mac does not answer', async () => {
    const device = {
      platform: 'android' as const,
      name: 'Phone',
      role: 'companion' as const,
      engineName: 'Sam’s Mac',
    };
    const app = await subpage({ ...on('some', { searching: 'whole' }), device });
    await waitFor(() => expect(text(settings())).toContain('so far'));
    app.engine.drop();
    app.engine.changed();
    await waitFor(() => expect(text(settings())).not.toContain('so far'));
    expect(settings().querySelector('.spin')).toBeNull();
  });

  it('offers no check or search while Mail cannot give', async () => {
    const options = { ...on('some'), noMail: 'Connect a Google account in Mail first.' };
    const engine = fakeEngine({ modules: ['mail', 'money'], ...options });
    engine.money.act('mail_sender', {
      address: 'cards@harbourbank.example',
      on: true,
      back: 'new',
    });
    await subpage(options, 1440, engine);
    await waitFor(() => expect(text(settings())).toContain('Approved senders (1)'));
    expect(within(settings()).queryByRole('button', { name: 'Check now' })).toBeNull();
    const find = within(settings()).getByRole('button', { name: 'Find new senders' });
    expect((find as HTMLButtonElement).disabled).toBe(true);
  });

  it('says a sender has gone from under its window', async () => {
    let gone = false;
    const options = on('some');
    const engine = saying(options, () => (gone ? { senders: [] } : {}));
    const app = await subpage(options, 1440, engine);
    await waitFor(() => senderRow('cards@harbourbank.example'));
    const window = await openSender(app, 'cards@harbourbank.example');
    gone = true;
    engine.changed();
    await waitFor(() => expect(text(window)).toContain('That sender is not here any more.'));
  });

  it('keeps the keyboard when stepping reaches an end', async () => {
    const app = await subpage(on('some'));
    await waitFor(() => senderRow('statements@harbourbank.example'));
    const window = await openSender(app, 'statements@harbourbank.example');
    const next = within(window).getByRole('button', { name: 'Next sender' }) as HTMLButtonElement;
    while (!next.disabled) await app.user.click(next);
    await waitFor(() => expect(document.activeElement?.getAttribute('aria-label')).toBe('Close'));
  });
});

describe('outside Settings', () => {
  const offer = () => screen.getByRole('button', { name: 'Get statements from Mail' });

  it('offers it beside adding a file where there is nothing yet', async () => {
    const app = await open({ money: { empty: true } });
    expect(screen.getByRole('button', { name: 'Add statement files' })).toBeTruthy();
    await app.user.click(offer());
    await waitFor(() => expect(master()).toBeTruthy());
  });

  it('says why where Mail cannot give, and leads there', async () => {
    const app = await open({
      money: { empty: true },
      noMail: 'Connect a Google account in Mail first.',
    });
    expect(text(document.body)).toContain('Connect a Google account in Mail first.');
    expect(screen.queryByRole('button', { name: 'Get statements from Mail' })).toBeNull();
    await app.user.click(screen.getByRole('button', { name: 'Open Mail’s settings' }));
    await waitFor(() =>
      expect(
        within(settings()).getAllByRole('heading', { name: 'Google account' })[0],
      ).toBeTruthy(),
    );
  });

  it('says on Overview that senders were found, until dismissed or decided', async () => {
    const app = await open(on('some'));
    const line = () => screen.queryByText(/Mail has statements from 3 senders/);
    await waitFor(() => expect(line()).toBeTruthy());
    await app.user.click(screen.getByRole('button', { name: 'Choose senders' }));
    await waitFor(() => expect(use('statements@harbourbank.example')).toBeTruthy());
    // Seen there, so it has said what it had to.
    await app.user.keyboard('{Escape}');
    await waitFor(() => expect(line()).toBeNull());
  });

  it('says that files are coming from Mail', async () => {
    await open(on('some', { checking: true }));
    await waitFor(() => expect(text(document.body)).toContain('Getting statements from Mail'));
  });

  it('is found by the command menu and by Settings search', async () => {
    const app = await open(on('some'));
    await app.user.keyboard('{Meta>}k{/Meta}');
    await app.user.type(screen.getByRole('combobox'), 'from mail');
    const options = within(dialog('Command menu')).getAllByRole('option');
    expect(options.map((o) => text(o)).join()).toContain('Statements from Mail');
    await app.user.click(options.find((o) => text(o).includes('Get statements from Mail'))!);
    await waitFor(() => expect(master()).toBeTruthy());
  });
});

describe('what the engine would refuse or say', () => {
  const to = (app: App, address: string, back: string, onIt = true) =>
    app.engine.money.act('mail_sender', { address, on: onIt, back });

  it('sends nothing when the time chosen is the one already set', async () => {
    const app = await subpage(on('some'));
    to(app, 'no-reply@northway.example', 'three');
    app.engine.changed();
    await waitFor(() =>
      expect(text(senderRow('no-reply@northway.example'))).toContain('· 3 months'),
    );
    const window = await openSender(app, 'no-reply@northway.example');
    await app.user.click(within(window).getByRole('radio', { name: '3 months' }));
    expect(acts(app, 'mail_sender')).toEqual([]);
  });

  it('says a sender was turned on, with Undo', async () => {
    const app = await subpage(on('some'));
    await app.user.click(await waitFor(() => use('no-reply@northway.example')));
    await app.user.click(within(dialog('How far back?')).getByRole('button', { name: '3 months' }));
    await waitFor(() => expect(screen.getByText('Sender turned on.')).toBeTruthy());
    await settle();
    await app.user.click(screen.getByRole('button', { name: 'Undo' }));
    await waitFor(() =>
      expect(use('no-reply@northway.example').getAttribute('aria-checked')).toBe('false'),
    );
  });

  it('searches every time it is turned on, and then fetches from those already on', async () => {
    const app = await subpage(on('some', { slow: true }));
    to(app, 'no-reply@northway.example', 'three');
    app.engine.money.settle();
    app.engine.changed();
    await settle();
    await app.user.click(master());
    await waitFor(() => expect(master().getAttribute('aria-checked')).toBe('false'));
    await settle();
    await app.user.click(master());
    await waitFor(() => expect(text(settings())).toContain('Searching your mail for new senders'));
    app.engine.money.settle();
    await waitFor(() => expect(text(settings())).toContain('Looking for new statements'));
  });
});

describe('the line on Overview, once dismissed', () => {
  const line = () => screen.queryByText(/^Mail has statements from/);

  it('returns for a sender that was not there, even where the count is the same', async () => {
    localStorage.clear();
    const app = await open(on('some'));
    await waitFor(() => expect(line()).toBeTruthy());
    await app.user.click(screen.getByRole('button', { name: 'Dismiss: statements from Mail' }));
    expect(line()).toBeNull();
    // One is decided and another found: three wait, as before.
    app.engine.money.act('mail_sender', {
      address: 'no-reply@northway.example',
      on: false,
      back: 'twelve',
    });
    app.engine.changed();
    await settle();
    expect(line()).toBeNull();
    app.engine.money.found('loans@quayside.example');
    app.engine.changed();
    await waitFor(() => expect(text(line()!)).toContain('3 senders'));
    localStorage.clear();
  });
});

describe('a settings row with a switch', () => {
  it('is all target for the master switch, while a sender opens its window', async () => {
    const app = await subpage(on('some'));
    await app.user.click(
      await waitFor(() => within(settings()).getByText('cards@harbourbank.example')),
    );
    await waitFor(() => expect(dialog('cards@harbourbank.example')).toBeTruthy());
    await app.user.keyboard('{Escape}');
    await app.user.click(within(settings()).getByText(/Mail hands over the files/));
    await waitFor(() => expect(master().getAttribute('aria-checked')).toBe('false'));
  });
});

describe('a search for new senders, and a check', () => {
  const top = () => settings().querySelector<HTMLElement>('.tx-mailstate')!;
  const find = () => within(settings()).getByRole('button', { name: 'Find new senders' });
  /** The group the search is asked for in. */
  const below = () => find().closest<HTMLElement>('.group')!;

  it.each(['whole', 'short'] as const)(
    'shows a %s search where it is asked for, and not at the top',
    async (searching) => {
      await subpage(on('some', { searching }));
      await waitFor(() =>
        expect(within(below()).getByRole('status').textContent?.trim()).toBe(
          'Searching your mail for new senders',
        ),
      );
      expect(text(below())).toMatch(/\d s so far/);
      expect(below().querySelector('.spin')).toBeTruthy();
      expect(text(top())).toContain('Last checked today 09:00');
      expect(text(top())).not.toContain('Searching');
      expect(top().querySelector('.spin')).toBeNull();
    },
  );

  /** With one sender approved, so that there is something to check. */
  async function approved(options: FakeOptions) {
    const engine = fakeEngine({ modules: ['mail', 'money'], ...options });
    const back = { address: 'cards@harbourbank.example', on: true, back: 'new' };
    engine.money.act('mail_sender', back);
    const app = await subpage(options, 1440, engine);
    await waitFor(() => expect(text(settings())).toContain('Approved senders ('));
    return app;
  }
  const off = (name: string) =>
    within(settings()).getByRole('button', { name }).getAttribute('aria-disabled') === 'true';

  it.each([
    ['nothing under way', {}, false, false],
    ['a check', { checking: true }, true, false],
    ['a full search', { searching: 'whole' }, false, true],
    ['a short search', { searching: 'short' }, false, true],
    ['both', { checking: true, searching: 'whole' }, true, true],
  ] as const)('puts off only what is under way: %s', async (_, mail, check, search) => {
    await approved(on('some', mail));
    await waitFor(() => expect(off('Find new senders')).toBe(search));
    expect(off('Check now')).toBe(check);
  });

  it('checks while a search goes on, and says each in its own place', async () => {
    const app = await approved(on('some', { slow: true }));
    await app.user.click(find());
    await waitFor(() => expect(text(below())).toContain('Searching your mail'));
    await app.user.click(within(settings()).getByRole('button', { name: 'Check now' }));
    await waitFor(() => expect(text(top())).toContain('Looking for new statements'));
    expect(acts(app, 'mail_check')).toHaveLength(1);
    expect(text(top())).toMatch(/\d s so far/);
    expect(text(below())).toContain('Searching your mail for new senders');
    expect(text(below())).not.toContain('Looking for');
  });

  const lastSearched = () => text(settings()).match(/Last searched/g)?.length ?? 0;

  it('says how the last search ended, under its button', async () => {
    await subpage(on('some', { searched: { found: 2 } }));
    await waitFor(() =>
      expect(text(below())).toContain('Last searched today 08:30 · 2 new senders'),
    );
    expect(text(top())).toContain('Last checked today 09:00');
    expect(text(top())).not.toContain('searched');
  });

  it('says nothing of a search where none has ended', async () => {
    await subpage(on('some'));
    await waitFor(() => senderRow('cards@harbourbank.example'));
    expect(lastSearched()).toBe(0);
  });

  it('leaves Last checked alone when a search ends', async () => {
    const app = await subpage(on('some', { slow: true }));
    await app.user.click(find());
    await waitFor(() => expect(text(below())).toContain('Searching your mail'));
    app.engine.money.settle();
    await waitFor(() => expect(text(below())).toContain('Last searched today 10:20'));
    expect(text(below())).not.toContain('Searching your mail');
    expect(text(top())).toContain('Last checked today 09:00');
  });

  it('brings the progress into view when Search is pressed, and not otherwise', async () => {
    const brought: string[] = [];
    const before = Element.prototype.scrollIntoView;
    Element.prototype.scrollIntoView = function (this: Element) {
      if (this.matches('.tx-searched')) brought.push(text(this));
    };
    try {
      const app = await subpage(on('some', { searched: { found: 2 }, slow: true }));
      await waitFor(() => expect(text(below())).toContain('Last searched'));
      expect(brought).toEqual([]);
      await app.user.click(find());
      await waitFor(() => expect(brought).toHaveLength(1));
      expect(brought[0]).toContain('Searching your mail');
    } finally {
      Element.prototype.scrollIntoView = before;
    }
  });

  it('leaves the page alone when a search that nobody pressed for ends', async () => {
    const brought: Element[] = [];
    const before = Element.prototype.scrollIntoView;
    Element.prototype.scrollIntoView = function (this: Element) {
      if (this.matches('.tx-searched')) brought.push(this);
    };
    const rect = vi
      .spyOn(Element.prototype, 'getBoundingClientRect')
      .mockImplementation(() => new DOMRect(0, 100, 100, 20));
    try {
      const app = await subpage(on(undefined, { slow: true }));
      app.engine.money.setMail(false);
      app.engine.money.setMail(true);
      app.engine.changed();
      await waitFor(() => expect(text(below())).toContain('Searching your mail'));
      app.engine.money.settle();
      await waitFor(() => expect(text(below())).toContain('Last searched'));
      await settle();
      expect(brought).toEqual([]);
    } finally {
      rect.mockRestore();
      Element.prototype.scrollIntoView = before;
    }
  });

  it.each([
    ['keeps how it ended in view, as senders it found push it down', 100, true],
    ['does not go there when it ends out of view', 5000, false],
    ['nor when only its edge is', 765, false],
  ])('%s', async (_, at, kept) => {
    const brought: string[] = [];
    const rows = () => document.querySelectorAll('.tx-sender').length;
    /** How many senders there were when the line was last where it is looked at. */
    let then = 0;
    const before = Element.prototype.scrollIntoView;
    Element.prototype.scrollIntoView = function (this: Element) {
      if (this.matches('.tx-searched')) brought.push(text(this));
      then = rows();
    };
    const rect = vi
      .spyOn(Element.prototype, 'getBoundingClientRect')
      .mockImplementation(() => new DOMRect(0, rows() > then ? 5000 : at, 100, 20));
    try {
      const app = await subpage(on('some', { slow: true }));
      await app.user.click(find());
      await waitFor(() => expect(brought).toHaveLength(1));
      // A sender shows while a search still goes on, as where a short one follows at once.
      brought.length = 0;
      app.engine.money.found('new@quayside.example');
      await waitFor(() => expect(text(settings())).toContain('new@quayside.example'));
      await settle();
      expect(brought.length > 0).toBe(kept);
      brought.length = 0;
      app.engine.money.found('late@quayside.example');
      app.engine.money.settle();
      await waitFor(() => expect(text(below())).toContain('Last searched today 10:20'));
      await settle();
      expect(brought.length > 0).toBe(kept);
    } finally {
      rect.mockRestore();
      Element.prototype.scrollIntoView = before;
    }
  });
});

describe('where no sender is known', () => {
  const NONE = 'No mails with statements were found.';
  const times = (words: string) => text(settings()).split(words).length - 1;

  it.each([
    ['after a search', { searched: { found: 0 } }, 'Last searched today 08:30.'],
    [
      'after a search that ran out of time',
      { searched: { found: 0, late: true } },
      'Last searched today 08:30, and ran out of time.',
    ],
  ])('says so once %s, and says Last searched once', async (_, mail, said) => {
    await subpage(on('none', mail));
    await waitFor(() => expect(text(settings())).toContain(NONE));
    expect(text(settings())).toContain(said);
    expect(times('Last searched')).toBe(1);
  });

  it('does not call a check a search', async () => {
    await subpage(on('none', {}));
    await waitFor(() => expect(text(settings())).toContain(NONE));
    expect(times('Last searched')).toBe(0);
  });

  it('says it for a search that has ended without any check', async () => {
    await subpage(on(undefined, { searched: { found: 0 } }));
    await waitFor(() => expect(text(settings())).toContain(NONE));
    expect(text(settings())).toContain('Last searched today 08:30.');
  });

  it('does not say so while a search goes on', async () => {
    await subpage(on('none', { searching: 'whole' }));
    await waitFor(() => expect(text(settings())).toContain('Searching your mail'));
    expect(text(settings())).not.toContain(NONE);
  });
});
