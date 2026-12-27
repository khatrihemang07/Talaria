/** Auto Apply's screens once mails have found their job: what each says, asks and offers. */
import { screen, waitFor, within } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import { mailJobs } from '../../test/fake-apply';
import { type FakeOptions, fakeEngine, PHONE } from '../../test/fake-engine';
import { changes, places, renderApp, settle } from '../../test/render';

type App = Awaited<ReturnType<typeof renderApp>>;

async function inApply(options: FakeOptions = {}, width = 1440) {
  const all: FakeOptions = {
    modules: ['apply', 'mail'],
    apply: { jobs: mailJobs() },
    ...options,
  };
  const app = await renderApp(all, width, fakeEngine(all));
  await app.user.click(within(places()).getByRole('button', { name: /^Auto Apply/ }));
  return app;
}
const dialog = () => screen.getByRole('dialog');
const pane = () => within(dialog());
const footer = () => [...dialog().querySelectorAll('.mf button')].map((b) => b.textContent?.trim());
const titles = () => [...document.querySelectorAll('#col .item .hit b')].map((b) => b.textContent);
const item = (id: string) => document.querySelector<HTMLElement>(`#col [data-row="${id}"]`)!;
const state = (id: string) => item(id).querySelector('.st')!.textContent!.trim();
const named = (engine: ReturnType<typeof fakeEngine>, name: string) =>
  changes(engine)
    .map((c) => c.params as unknown as { name: string; input: unknown })
    .filter((p) => p.name === name)
    .map((p) => p.input);
const mails = () => pane().getByRole('region', { name: 'Mails' });
const rows = (inside: HTMLElement) => [...inside.querySelectorAll('.mailrow')];

async function unfold(app: App) {
  const over = document.querySelector<HTMLElement>('.gfold[aria-expanded="false"]');
  if (over) {
    await app.user.click(over);
    await settle();
  }
}
async function open(app: App, id: string) {
  await unfold(app);
  await app.user.click(item(id).querySelector<HTMLElement>('.hit')!);
  await screen.findByRole('dialog');
  await waitFor(() => expect(pane().queryAllByText('Reading')).toHaveLength(0));
}
async function fullPage(app: App, id: string) {
  await open(app, id);
  await app.user.click(pane().getByRole('button', { name: 'Open full page' }));
  await screen.findByRole('tab', { name: 'Job' });
  await settle();
}

describe('the states of what was heard', () => {
  it('says each in the table, with what waits under Needs you and a no under Over', async () => {
    const app = await inApply();
    await unfold(app);
    expect(state('asks')).toBe('Asks you');
    expect(state('offer')).toBe('Asks you');
    expect(state('interview')).toBe('Interview');
    expect(state('rejected')).toBe('Rejected');
    expect(state('received')).toBe('Received');
    expect(state('quiet')).toBe('Applied');
    expect(state('maybe')).toBe('Applied');
    expect(item('asks').textContent).toContain('Take the test by Wed 30 Dec');
    expect(item('quiet').textContent).toContain('No reply in 31 days');
  });

  it('offers Open on a job that asks, Check where a mail may be its own', async () => {
    await inApply();
    expect(within(item('asks')).getByRole('button', { name: /^Open: Web Engineer/ })).toBeTruthy();
    expect(
      within(item('offer')).getByRole('button', { name: /^Open: Software Engineer/ }),
    ).toBeTruthy();
    expect(
      within(item('call')).getByRole('button', { name: /^Check: Backend Engineer/ }),
    ).toBeTruthy();
    // A suggestion that asks nothing stays out of the way.
    expect(within(item('maybe')).queryByRole('button', { name: /^Check/ })).toBeNull();
    expect(titles().slice(0, 3).sort()).toEqual(
      ['Backend Engineer', 'Software Engineer', 'Web Engineer'].sort(),
    );
  });

  it('says them on a phone row too', async () => {
    await inApply({ device: PHONE }, 390);
    expect(state('interview')).toBe('Interview');
    expect(within(item('asks')).getByRole('button', { name: /^Open:/ })).toBeTruthy();
  });

  it('filters by them, an offer counted with what asks', async () => {
    const app = await inApply();
    await app.user.click(screen.getByRole('button', { name: 'State' }));
    const menu = await screen.findByRole('dialog', { name: 'State' });
    const box = await within(menu).findByRole('checkbox', { name: /^Asks you/ });
    expect(box.closest('label')!.textContent).toContain('2');
    expect(within(menu).queryByRole('checkbox', { name: /^offer/i })).toBeNull();
    for (const name of [/^Interview/, /^Rejected/, /^Received/])
      expect(within(menu).getByRole('checkbox', { name })).toBeTruthy();
    await app.user.click(box);
    await waitFor(() => expect(titles()).toEqual(['Web Engineer', 'Software Engineer']));
    await app.user.click(within(menu).getByRole('checkbox', { name: /^Asks you/ }));
    await waitFor(() => expect(titles().length).toBeGreaterThan(3));
  });

  it('lists what asks under Home, and names the state in the command menu', async () => {
    const all: FakeOptions = { modules: ['apply', 'mail'], apply: { jobs: mailJobs() } };
    const app = await renderApp(all, 1440, fakeEngine(all));
    const waiting = screen.getByRole('region', { name: 'Waiting for you' });
    expect(waiting.textContent).toContain('Take the test by Wed 30 Dec');
    expect(waiting.textContent).toContain('Probably for this job: Choose a time');
    await app.user.click(within(places()).getByRole('button', { name: /^Auto Apply/ }));
    await settle();
    await app.user.keyboard('{Meta>}k{/Meta}');
    await app.user.type(screen.getByRole('combobox'), 'Web Engineer');
    const menu = screen.getByRole('dialog', { name: 'Command menu' });
    const found = within(menu)
      .getAllByRole('option')
      .map((o) => o.textContent!.trim());
    expect(found).toContain('Web Engineer at Fabrikam Asks you');
  });
});

describe('a job with mails', () => {
  it('shows the newest two in its window, apart from the messages', async () => {
    const jobs = mailJobs();
    const asks = jobs.find((j) => j.row.id === 'asks')!;
    asks.detail.mails = [
      ...asks.detail.mails!,
      { ...asks.detail.mails![1]!, id: 'third', subject: 'Welcome', at: '2026-12-23T10:01' },
    ];
    const app = await inApply({ apply: { jobs } });
    await open(app, 'asks');
    const block = mails();
    expect(rows(block)).toHaveLength(2);
    expect(rows(block)[0]!.textContent).toContain('Fabrikam Careers');
    expect(rows(block)[0]!.textContent).toContain('A next step for Web Engineer');
    expect(rows(block)[0]!.textContent).toContain(
      '“Please complete the coding test by Wed 30 Dec.”',
    );
    expect(within(block).getByRole('button', { name: 'All 3 mails' })).toBeTruthy();
    const messages = pane().getByRole('region', { name: 'Messages' });
    expect(messages.querySelector('.mailrow')).toBeNull();
    await app.user.click(within(block).getByRole('button', { name: 'All 3 mails' }));
    await screen.findByRole('tab', { name: 'Job' });
    expect(rows(screen.getByRole('region', { name: 'Mails' }))).toHaveLength(3);
  });

  it('opens a mail in Mail', async () => {
    const app = await inApply();
    await open(app, 'interview');
    await app.user.click(rows(mails())[0] as HTMLElement);
    await waitFor(() =>
      expect(
        app.engine.calls.some(
          (c) =>
            c.method === 'module_query' &&
            (c.params as { module: string }).module === 'mail' &&
            (c.params as { input?: { id?: string } }).input?.id === 't-interview-next',
        ),
      ).toBe(true),
    );
  });

  it('asks to be done or opened while something waits', async () => {
    const app = await inApply();
    await open(app, 'asks');
    expect(pane().getByRole('heading', { name: 'Asks you' })).toBeTruthy();
    expect(dialog().textContent).toContain('Take the test by Wed 30 Dec');
    expect(dialog().textContent).toContain('It waits under Needs you until you press Done.');
    expect(footer()).toEqual(['Done', 'Open the mail', 'Open full page']);
    await app.user.click(pane().getByRole('button', { name: 'Done' }));
    await waitFor(() => expect(named(app.engine, 'mail_done')).toEqual([{ id: 'asks-next' }]));
    expect(await screen.findByText('Marked done.')).toBeTruthy();
    await app.user.click(screen.getByRole('button', { name: 'Undo' }));
    await waitFor(() => expect(item('asks').textContent).toContain('Take the test'));
  });

  it('opens the mail of an interview, and says what a no means', async () => {
    const app = await inApply();
    await open(app, 'interview');
    expect(footer()).toEqual(['Open the mail', 'Done', 'Open full page']);
    expect(dialog().textContent).toContain('They asked to talk. The mail has the details.');
    await app.user.keyboard('{Escape}');
    await unfold(app);
    await open(app, 'rejected');
    expect(pane().getByRole('heading', { name: 'Rejected' })).toBeTruthy();
    expect(dialog().textContent).toContain('Rejected after 2 days: “We will not be moving forward');
    expect(dialog().textContent).toContain('They wrote to say no.');
    expect(pane().queryByRole('button', { name: 'Not applying' })).toBeNull();
  });

  it('keeps the confirmation of a heard job with what was sent', async () => {
    const app = await inApply();
    await fullPage(app, 'interview');
    const sent = screen.getByRole('region', { name: 'What was sent' });
    expect(sent.textContent).toContain('Thank you. We have received your application.');
    const list = screen.getByRole('region', { name: 'Mails' });
    expect(rows(list)).toHaveLength(2);
    expect(screen.getByText('Interview', { selector: '.state' })).toBeTruthy();
  });

  it('says a quiet one has had no reply, and keeps its confirmation', async () => {
    const app = await inApply();
    await open(app, 'quiet');
    expect(dialog().textContent).toContain('No reply in 31 days');
    expect(dialog().textContent).toContain('Thank you. We have received your application.');
    expect(pane().queryByRole('region', { name: 'Mails' })).toBeNull();
  });
});

describe('while the Mail module is off', () => {
  const off: FakeOptions = { modules: ['apply'] };

  it('keeps each mail as words, with nothing to press that would do nothing', async () => {
    const app = await inApply(off);
    await open(app, 'asks');
    expect(rows(mails())).toHaveLength(2);
    expect(rows(mails())[0]!.textContent).toContain('A next step for Web Engineer');
    expect(mails().querySelector('button.mailrow')).toBeNull();
    expect(footer()).toEqual(['Done', 'Open full page']);
  });

  it('offers no way into Mail for an interview, on the window or the page', async () => {
    const app = await inApply(off);
    await open(app, 'interview');
    expect(footer()).toEqual(['Done', 'Open full page']);
    await app.user.click(pane().getByRole('button', { name: 'Open full page' }));
    await screen.findByRole('tab', { name: 'Job' });
    await settle();
    expect(screen.queryByRole('button', { name: 'Open the mail' })).toBeNull();
    expect(document.querySelector('button.mailrow')).toBeNull();
    expect(rows(screen.getByRole('region', { name: 'Mails' }))).toHaveLength(2);
  });

  it('shows a suggested mail as words too, and still takes the answer', async () => {
    const app = await inApply(off);
    await open(app, 'maybe');
    const box = pane().getByRole('region', { name: 'Probably about this job' });
    expect(box.querySelector('.mailrow')!.tagName).not.toBe('BUTTON');
    expect(within(box).getByRole('button', { name: 'Yes' })).toBeTruthy();
  });
});

describe('a mail that is probably about a job', () => {
  const suggestion = () => pane().getByRole('region', { name: 'Probably about this job' });

  it('says why and changes nothing before Yes', async () => {
    const app = await inApply();
    await open(app, 'maybe');
    const box = suggestion();
    expect(box.textContent).toContain('About your application');
    expect(box.textContent).toContain('only this one has had no answer');
    expect(named(app.engine, 'mail_yes')).toEqual([]);
    await app.user.click(within(box).getByRole('button', { name: 'Yes' }));
    await waitFor(() => expect(named(app.engine, 'mail_yes')).toEqual([{ id: 'maybe-mail' }]));
    expect(
      await screen.findByText('Placed with Frontend Engineer. It reads Rejected.'),
    ).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Undo' })).toBeTruthy();
    await waitFor(() =>
      expect(pane().queryByRole('region', { name: 'Probably about this job' })).toBeNull(),
    );
  });

  it('lists the other jobs it could be, and none of them', async () => {
    const app = await inApply();
    await open(app, 'maybe');
    await app.user.click(within(suggestion()).getByRole('button', { name: 'Another job' }));
    const menu = await screen.findByRole('dialog', { name: 'Which job is it about?' });
    expect(
      within(menu)
        .getAllByRole('button')
        .map((b) => b.textContent!.trim()),
    ).toEqual([
      'Design Engineer, applied Tue 22 Dec',
      'Web Developer, applied Tue 22 Dec',
      'None of these',
    ]);
    await app.user.click(within(menu).getByRole('button', { name: /^Web Developer/ }));
    await waitFor(() =>
      expect(named(app.engine, 'mail_other')).toEqual([{ id: 'maybe-mail', job: 'maybe-1' }]),
    );
    expect(await screen.findByText('Placed with Web Developer. It reads Rejected.')).toBeTruthy();
  });

  it('leaves the mail alone on None of these, with Undo', async () => {
    const app = await inApply();
    await open(app, 'call');
    await app.user.click(within(suggestion()).getByRole('button', { name: 'Another job' }));
    const menu = await screen.findByRole('dialog', { name: 'Which job is it about?' });
    await app.user.click(within(menu).getByRole('button', { name: 'None of these' }));
    await waitFor(() =>
      expect(named(app.engine, 'mail_other')).toEqual([{ id: 'call-mail', job: null }]),
    );
    expect(await screen.findByText('Left the mail alone.')).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Undo' })).toBeTruthy();
  });

  it('stands on the full page too', async () => {
    const app = await inApply();
    await fullPage(app, 'maybe');
    expect(screen.getByRole('region', { name: 'Probably about this job' })).toBeTruthy();
  });
});

describe('the setting', () => {
  it('is a switch with a line, off at first, and says why Mail could give nothing', async () => {
    const app = await inApply({ noReplies: 'Press Start in Mail first.' });
    await app.user.keyboard('{Meta>},{/Meta}');
    const sheet = await screen.findByRole('dialog', { name: 'Settings' });
    await app.user.click(within(sheet).getByRole('button', { name: /^Auto Apply/ }));
    const flip = await within(sheet).findByRole<HTMLInputElement>('switch', {
      name: 'Follow replies in Mail',
    });
    expect(flip.getAttribute('aria-checked') ?? String(flip.checked)).toBe('false');
    expect(sheet.textContent).toContain('Sender, subject, time and one sentence are kept.');
    expect(sheet.textContent).toContain('Press Start in Mail first.');
  });
});
