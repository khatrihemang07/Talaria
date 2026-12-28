/** Statements from Mail, as the user sees and presses it. */
import { screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it } from 'vitest';
import type { FakeOptions } from '../../test/fake-engine';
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

async function open(options: FakeOptions, width = 1440) {
  const app = await renderApp({ modules: ['mail', 'money'], ...options }, width);
  await app.user.click(within(places()).getByRole('button', { name: /^Transactions/ }));
  await waitFor(() =>
    expect(screen.getByRole('radiogroup', { name: 'Transactions' })).toBeTruthy(),
  );
  return app;
}
const settings = () => dialog('Settings');
/** Settings, on Transactions' own subpage for Mail. */
async function subpage(options: FakeOptions, width = 1440) {
  const app = await open(options, width);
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
/** The row below a sender's, where how far back is changed. */
const farRow = (address: string) => senderRow(address).nextElementSibling as HTMLButtonElement;
const use = (address: string) =>
  within(settings()).getByRole('switch', { name: `Statements from ${address}` });

// What has been seen is kept on the device.
beforeEach(() => localStorage.clear());

describe('the subpage while it is off', () => {
  it('has only the switch and what it does', async () => {
    await subpage({ money: {} });
    expect(master().getAttribute('aria-checked')).toBe('false');
    expect(text(settings())).toContain('Mail hands over the files');
    expect(within(settings()).queryByRole('button', { name: 'Look again' })).toBeNull();
    expect(text(settings())).not.toContain('@');
  });

  it('looks for senders once it is turned on', async () => {
    const app = await subpage({ money: { slow: true } });
    await app.user.click(master());
    await waitFor(() => expect(text(settings())).toContain('Looking for senders'));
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
    await waitFor(() => expect(text(settings())).toContain('Last looked at'));
    expect(text(settings())).not.toContain('wait for you');
  });

  it('shows each with its address first, how many, the newest subject and what has no file', async () => {
    await subpage(on('some'));
    const row = await waitFor(() => senderRow('cards@harbourbank.example'));
    // The address is what is approved, so no name stands above or over it.
    expect(row.querySelector('b')!.textContent).toBe('cards@harbourbank.example');
    expect(text(row)).toContain('Harbour Cards');
    expect(text(row)).toContain('24 mails, Jan 2024 to Dec 2026');
    expect(text(row)).toContain('Card statement XXXX5310');
    expect(text(row)).toContain('5 of these have only a link, no file.');
    expect(text(settings())).toContain('Last looked at 09:00');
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
    expect(choices).toEqual(['12 months', 'Only new ones', '3 months', '6 months', 'Everything']);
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
    const app = await subpage(on('some', { busy: undefined }));
    app.engine.money.act('mail_sender', {
      address: 'no-reply@northway.example',
      on: true,
      back: 'three',
    });
    app.engine.changed();
    await waitFor(() => expect(text(settings())).toContain('Fetching, 3 files left'));
    await waitFor(() => expect(text(settings())).toContain('Last looked at 10:20'));
    await settle();
    expect(farRow('no-reply@northway.example').getAttribute('aria-label')).toBe(
      'How far back: 3 months',
    );
    await app.user.click(farRow('no-reply@northway.example'));
    await app.user.click(
      within(dialog('How far back?')).getByRole('button', { name: 'Everything' }),
    );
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
    expect(text(row)).toContain('there is nothing to fetch');
    expect(within(row).queryByRole('switch')).toBeNull();
  });

  it('says when none were found, and looks again', async () => {
    const app = await subpage(on('none'));
    await waitFor(() => expect(text(settings())).toContain('No mails with statements were found.'));
    await app.user.click(within(settings()).getByRole('button', { name: 'Look again' }));
    await waitFor(() => expect(acts(app, 'mail_find')).toHaveLength(1));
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
    await open(on('some', { busy: 'fetching' }));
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
    const back = () => farRow('no-reply@northway.example');
    await waitFor(() => expect(back().getAttribute('aria-label')).toBe('How far back: 3 months'));
    await app.user.click(back());
    await app.user.click(within(dialog('How far back?')).getByRole('button', { name: '3 months' }));
    expect(screen.queryByRole('dialog', { name: 'How far back?' })).toBeNull();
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
    await waitFor(() => expect(text(settings())).toContain('Looking for senders'));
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
  it('is all target, the master switch and a sender alike', async () => {
    const app = await subpage(on('some'));
    await app.user.click(
      await waitFor(() => within(settings()).getByText('cards@harbourbank.example')),
    );
    await waitFor(() => expect(dialog('How far back?')).toBeTruthy());
    await app.user.keyboard('{Escape}');
    await app.user.click(within(settings()).getByText(/Mail hands over the files/));
    await waitFor(() => expect(master().getAttribute('aria-checked')).toBe('false'));
  });
});
