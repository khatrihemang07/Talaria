/** Auto Apply's screens: the list, adding links, the questions, each reason to stop, the settings. */
import { fireEvent, screen, waitFor, within } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';
import {
  applyAttempt,
  applyJob,
  applyJobs,
  applyWaiting,
  DRAWING,
  manyFacts,
} from '../../test/fake-apply';
import { type FakeOptions, fakeEngine, PHONE } from '../../test/fake-engine';
import { changes, places, renderApp, settle, waitingList } from '../../test/render';
import { across, firstShown } from './strip';
import type { ApplyCost } from './types';
import { notedValue, quoted, repeats } from './words';

type App = Awaited<ReturnType<typeof renderApp>>;

async function inApply(
  options: FakeOptions = {},
  width = 1440,
  engine = undefined as ReturnType<typeof fakeEngine> | undefined,
) {
  const all = { modules: ['apply' as const], ...options };
  const app = await renderApp(all, width, engine ?? fakeEngine(all));
  await app.user.click(within(places()).getByRole('button', { name: /^Auto Apply/ }));
  return app;
}
/** A job's row, by "Title at Company" or by its site. */
const row = (name: RegExp) => {
  const [title, company] = name.source.split(' at ');
  if (name.source.startsWith('^')) return screen.getByRole('button', { name });
  return screen.getByRole('button', {
    name: new RegExp(company ? `^${title}\\s*${company}` : `^${title}`),
  });
};
const dialog = () => screen.getByRole('dialog');
const pane = () => within(dialog());
const button = (name: string | RegExp) => pane().getByRole('button', { name });
const main = () => dialog().querySelector<HTMLButtonElement>('.mf [data-main]');
const footer = () => [...dialog().querySelectorAll('.mf button')].map((b) => b.textContent?.trim());
/** What is over is folded until it is asked for. */
async function unfold(app: App) {
  const over = document.querySelector<HTMLElement>('.gfold[aria-expanded="false"]');
  if (over) {
    await app.user.click(over);
    await settle();
  }
}
async function open(app: App, name: RegExp) {
  await unfold(app);
  await app.user.click(row(name));
  await screen.findByRole('dialog');
  await waitFor(() => expect(pane().queryAllByText('Reading')).toHaveLength(0));
}
const named = (engine: ReturnType<typeof fakeEngine>, name: string) =>
  changes(engine)
    .map((c) => c.params as unknown as { name: string; input: unknown })
    .filter((p) => p.name === name)
    .map((p) => p.input);
const reads = (engine: ReturnType<typeof fakeEngine>, name: string) =>
  engine.calls.filter(
    (c) => c.method === 'module_query' && (c.params as { name: string }).name === name,
  );

const group = (name: string) =>
  [...document.querySelectorAll<HTMLElement>('.gfold')].find(
    (b) => b.querySelector('b')!.textContent === name,
  )!;
const groups = () => [...document.querySelectorAll('.gfold b')].map((b) => b.textContent);
const asked = (engine: ReturnType<typeof fakeEngine>) =>
  (reads(engine, 'list').at(-1)!.params as { input: Record<string, unknown> }).input;
/** What a move asks the engine for. */
const place = (id: string, to: object) => ({ id, before: null, after: null, first: false, ...to });
const titles = () => [...document.querySelectorAll('#col .item .hit b')].map((b) => b.textContent);

describe('the list', () => {
  it('groups by stage, what needs you first and what is over folded', async () => {
    const app = await inApply();
    expect(groups()).toEqual(['Needs you', 'Ready to start', 'Queued', 'Applied', 'Over']);
    expect(group('Over').getAttribute('aria-expanded')).toBe('false');
    expect(screen.queryByText('Design Engineer')).toBeNull();
    await app.user.click(group('Over'));
    await screen.findByText('Design Engineer');
    expect(asked(app.engine).folded).toBeUndefined();
  });

  it('names a job by its site and number until the posting is read', async () => {
    await inApply();
    const job = screen.getByRole('button', { name: /^careers\.alder\.example/ });
    expect(job.textContent).toContain('9001');
  });

  it('says the state in the row and offers a button only where the job needs the user', async () => {
    await inApply();
    const of = (title: string) => screen.getByText(title).closest<HTMLElement>('.item')!;
    expect(of('Data Engineer').textContent).toContain('Stuck');
    expect(within(of('Data Engineer')).getByRole('button', { name: /^Tell it: / })).toBeTruthy();
    expect(of('QA Lead').textContent).toContain('Stopped by you');
    expect(within(of('Frontend Engineer')).queryAllByRole('button')).toHaveLength(1);
  });

  it('filters by a stage from the strip and lets go on a second press', async () => {
    const app = await inApply();
    const stage = within(screen.getByRole('group', { name: 'Stages' })).getByRole('button', {
      name: /^Applied/,
    });
    await app.user.click(stage);
    await waitFor(() => expect(groups()).toEqual(['Applied']));
    expect(asked(app.engine).stage).toBe('applied');
    await app.user.click(stage);
    await waitFor(() => expect(groups()).toHaveLength(5));
  });

  it('filters by a day of the week, and steps a week back', async () => {
    const app = await inApply();
    await app.user.click(screen.getByRole('button', { name: /^Fri 25 Dec, 1 updated/ }));
    await waitFor(() => expect(titles()).toEqual(['Full Stack Engineer']));
    expect(
      screen.getByRole<HTMLButtonElement>('button', { name: /^Sun 27 Dec, still/ }).disabled,
    ).toBe(true);
    await app.user.click(screen.getByRole('button', { name: 'Earlier week' }));
    await waitFor(() => expect(asked(app.engine).week).toBe('2026-12-14'));
    expect(asked(app.engine).day).toBeUndefined();
  });

  it('asks once typing rests, and keeps the search while elsewhere', async () => {
    const app = await inApply();
    const before = reads(app.engine, 'list').length;
    await app.user.type(screen.getByRole('searchbox', { name: 'Search jobs' }), 'harbor');
    await waitFor(() => expect(titles()).toEqual(['UI Engineer']));
    expect(reads(app.engine, 'list').length).toBeLessThanOrEqual(before + 2);
    await app.user.click(within(places()).getByRole('button', { name: /^Home/ }));
    await app.user.click(within(places()).getByRole('button', { name: /^Auto Apply/ }));
    expect(screen.getByRole<HTMLInputElement>('searchbox', { name: 'Search jobs' }).value).toBe(
      'harbor',
    );
    await app.user.click(screen.getByRole('button', { name: 'Clear filters' }));
    await waitFor(() => expect(titles().length).toBeGreaterThan(5));
  });

  it('never lets an older answer overwrite a newer one', async () => {
    const app = await inApply();
    const release = app.engine.hold('module_query');
    await app.user.click(screen.getByRole('radio', { name: 'None' }));
    await app.user.click(screen.getByRole('radio', { name: 'Date' }));
    release();
    await settle();
    expect(screen.getByRole('radio', { name: 'Date' }).getAttribute('aria-checked')).toBe('true');
    expect(groups()[0]).toBe('Today');
  });

  it('sorts and filters from a heading', async () => {
    const app = await inApply();
    await app.user.click(screen.getByRole('button', { name: 'State' }));
    const menu = await screen.findByRole('dialog', { name: 'State' });
    await app.user.click(within(menu).getByRole('button', { name: 'A to Z' }));
    await waitFor(() => expect(asked(app.engine).sort).toEqual({ by: 'state', down: false }));
    await app.user.click(await within(menu).findByRole('checkbox', { name: /^Stuck/ }));
    await waitFor(() => expect(titles()).toEqual(['Data Engineer']));
    await app.user.keyboard('{Escape}');
    expect(screen.getByRole('button', { name: 'State, sorted A to Z, filtered' })).toBeTruthy();
    expect(screen.queryByRole('button', { name: /^Move up/ })).toBeNull();
  });

  it('says a cost under one cent is that, in its column and on an attempt', async () => {
    const jobs = [applyJob({ id: 'a', title: 'UI', company: 'Acme', usd: 0.004 })];
    jobs[0]!.detail = { attempts: [applyAttempt({ usd: 0.004 })] };
    const app = await inApply({ apply: { jobs } });
    await app.user.click(screen.getByRole('button', { name: 'Columns' }));
    const menu = await screen.findByRole('dialog', { name: 'Columns' });
    await app.user.click(within(menu).getByRole('checkbox', { name: 'AI cost' }));
    await app.user.keyboard('{Escape}');
    expect(screen.getByText('Under $0.01')).toBeTruthy();
    await open(app, /UI at Acme/);
    await app.user.click(button('Open full page'));
    await app.user.click(await screen.findByRole('tab', { name: 'Attempts' }));
    expect(await screen.findByText(/AI cost under \$0\.01$/)).toBeTruthy();
  });

  it('adds columns, none of them at first', async () => {
    const app = await inApply();
    expect(screen.queryByRole('columnheader', { name: /^Pay/ })).toBeNull();
    await app.user.click(screen.getByRole('button', { name: 'Columns' }));
    const menu = await screen.findByRole('dialog', { name: 'Columns' });
    await app.user.click(within(menu).getByRole('checkbox', { name: 'Pay' }));
    expect(screen.getByRole('columnheader', { name: 'Pay', hidden: true })).toBeTruthy();
  });

  it('starts every ready job but the ones the user stopped, or the ones ticked', async () => {
    const app = await inApply();
    await app.user.click(screen.getByRole('button', { name: 'Start 1' }));
    await waitFor(() => expect(named(app.engine, 'start')).toEqual([{ ids: [] }]));
    expect(screen.getByText('QA Lead')).toBeTruthy();
    await app.user.click(screen.getByRole('checkbox', { name: 'Select QA Lead at Bramble' }));
    await app.user.click(await screen.findByRole('button', { name: 'Start 1' }));
    await waitFor(() => expect(named(app.engine, 'start').at(-1)).toEqual({ ids: ['halted'] }));
  });

  it('offers to start only what is ticked while a search is on', async () => {
    const app = await inApply();
    await app.user.type(screen.getByRole('searchbox', { name: 'Search jobs' }), 'alder');
    await waitFor(() => expect(titles()).toEqual(['careers.alder.example']));
    expect(screen.queryByRole('button', { name: /^Start \d/ })).toBeNull();
    await app.user.click(screen.getByRole('checkbox', { name: /^Select careers\.alder/ }));
    await app.user.click(await screen.findByRole('button', { name: 'Start 1' }));
    await waitFor(() => expect(named(app.engine, 'start')).toEqual([{ ids: ['ready'] }]));
  });

  it('never moves the last loaded job to the very end', async () => {
    const jobs = ['a', 'b', 'c', 'd'].map((id) =>
      applyJob({ id, title: id.toUpperCase(), company: 'Acme' }),
    );
    const app = await inApply({ apply: { jobs, page: 3 } });
    expect(
      screen.getByRole<HTMLButtonElement>('button', { name: 'Move down: C at Acme' }).disabled,
    ).toBe(true);
    await app.user.click(screen.getByRole('button', { name: 'Move down: B at Acme' }));
    await waitFor(() => expect(named(app.engine, 'reorder')).toEqual([place('b', { after: 'c' })]));
  });

  it('starts a stopped job again from its row', async () => {
    const app = await inApply();
    await app.user.click(screen.getByRole('button', { name: 'Start again: QA Lead at Bramble' }));
    await waitFor(() => expect(named(app.engine, 'start')).toEqual([{ ids: ['halted'] }]));
  });

  it('reorders the queue and Ready from the keyboard', async () => {
    const jobs = ['a', 'b', 'c'].map((id) =>
      applyJob({ id, title: id.toUpperCase(), company: 'Acme' }),
    );
    const app = await inApply({ apply: { jobs } });
    const up = screen.getByRole<HTMLButtonElement>('button', { name: 'Move up: C at Acme' });
    up.focus();
    await app.user.keyboard('{Enter}');
    await waitFor(() => expect(named(app.engine, 'reorder')).toEqual([place('c', { after: 'a' })]));
    await waitFor(() => expect(titles()).toEqual(['A', 'C', 'B']));
    expect(screen.getByText('Moved to position 2 of 3.')).toBeTruthy();
    expect(document.activeElement?.getAttribute('aria-label')).toBe('Move up: C at Acme');
    await app.user.click(screen.getByRole('button', { name: 'Move down: C at Acme' }));
    await waitFor(() =>
      expect(named(app.engine, 'reorder').at(-1)).toEqual(place('c', { after: 'b' })),
    );
  });

  it('keeps the arrows under a chosen stage, not under a search', async () => {
    const jobs = ['a', 'b'].map((id) => applyJob({ id, title: id.toUpperCase(), company: 'Acme' }));
    const app = await inApply({ apply: { jobs } });
    const stages = within(screen.getByRole('group', { name: 'Stages' }));
    await app.user.click(stages.getByRole('button', { name: /^Queued/ }));
    await waitFor(() => expect(asked(app.engine).stage).toBe('queued'));
    expect(screen.getByRole('button', { name: 'Move down: A at Acme' })).toBeTruthy();
    await app.user.type(screen.getByRole('searchbox', { name: 'Search jobs' }), 'acme');
    await waitFor(() => expect(screen.queryByRole('button', { name: /^Move down/ })).toBeNull());
  });

  it('offers a waiting job its options from the row', async () => {
    const jobs = [applyJob({ id: 'a', title: 'A', company: 'Acme' })];
    const app = await inApply({ apply: { jobs } });
    await app.user.click(screen.getByRole('button', { name: 'Options: A at Acme' }));
    const menu = await screen.findByRole('dialog', { name: 'Options for A at Acme' });
    await app.user.click(within(menu).getByRole('switch', { name: 'Review before sending' }));
    await waitFor(() =>
      expect(named(app.engine, 'change')).toEqual([
        { id: 'a', review: true, tailor: false, resume: null },
      ]),
    );
    await app.user.click(within(menu).getByRole('button', { name: 'Move back to Ready' }));
    await waitFor(() => expect(named(app.engine, 'stop')).toEqual([{ id: 'a' }]));
  });

  it('gives each reason to wait its own mark', async () => {
    await inApply();
    const mark = (title: string) =>
      screen.getByText(title).closest('.item')!.querySelector('.st svg')!.innerHTML;
    const titles_ = ['Product Engineer', 'UI Engineer', 'Platform Engineer', 'Backend Engineer'];
    const marks = [...titles_, 'QA Engineer', 'Data Engineer'].map(mark);
    expect(new Set(marks).size).toBe(marks.length);
  });

  it('reads times against the day the engine says it is', async () => {
    const at = '2026-12-26T10:20';
    await inApply({ apply: { jobs: [applyJob({ id: 'a', title: 'A', added: at, at })] } });
    const found = screen.getByText('A').closest('.item')!;
    expect(found.textContent).toContain('10:20');
    expect(found.textContent).not.toContain('Yesterday');
  });

  it('calls an unread job by its number', async () => {
    const jobs = [applyJob({ id: 'a', title: '', company: '', number: '4412908' })];
    await inApply({ apply: { jobs } });
    expect(screen.getByText('job 4412908')).toBeTruthy();
  });

  it('pauses the queue and resumes it', async () => {
    const app = await inApply();
    await app.user.click(screen.getByRole('button', { name: 'Pause' }));
    await screen.findByText(/Paused\. Nothing/);
    expect(screen.queryByRole('button', { name: 'Pause' })).toBeNull();
    await app.user.click(screen.getByRole('button', { name: 'Resume' }));
    await waitFor(() => expect(screen.queryByText(/Paused\. Nothing/)).toBeNull());
  });

  it('asks for more a page at a time', async () => {
    const app = await inApply({ apply: { page: 5 } });
    expect(titles()).toHaveLength(5);
    await app.user.click(screen.getByRole('button', { name: 'Show more' }));
    await waitFor(() => expect(titles()).toHaveLength(10));
  });

  it('steps through the jobs that wait from a row button', async () => {
    const app = await inApply();
    await app.user.click(screen.getByRole('button', { name: /^Tell it: Data Engineer/ }));
    await screen.findByRole('dialog', { name: 'Data Engineer' });
    expect(dialog().querySelector('.pos')!.textContent).toMatch(/of 10$/);
  });

  it('is worked from the keyboard: J moves, Return opens, Escape goes back to the row', async () => {
    const app = await inApply();
    await app.user.keyboard('j');
    await app.user.keyboard('j');
    const row = document.activeElement as HTMLElement;
    expect(row.textContent).toContain('Web Developer');
    await app.user.keyboard('{Enter}');
    await screen.findByRole('dialog', { name: 'Web Developer' });
    await settle();
    // The first Escape leaves a field, if one has the focus.
    await app.user.keyboard('{Escape}');
    if (screen.queryByRole('dialog')) await app.user.keyboard('{Escape}');
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    await waitFor(() => expect(document.activeElement).toBe(row));
  });

  it('steps on into the next page from the job window', async () => {
    const jobs = ['a', 'b', 'c', 'd', 'e'].map((id) =>
      applyJob({ id, stop: 'stuck', title: `Job ${id}`, company: 'Acme' }),
    );
    const app = await inApply({ apply: { jobs, page: 3 } });
    await app.user.click(screen.getByRole('button', { name: /^Tell it: Job a/ }));
    await screen.findByRole('dialog', { name: 'Job a' });
    const position = () => dialog().querySelector('.pos')!.textContent;
    await app.user.keyboard('j');
    await app.user.keyboard('j');
    await waitFor(() => expect(position()).toBe('3 of 5'));
    await app.user.keyboard('j');
    await screen.findByRole('dialog', { name: 'Job d' });
  });

  it('shows nothing as running while the Mac cannot be reached', async () => {
    const app = await inApply({ device: PHONE }, 390);
    app.engine.stop();
    app.engine.changed();
    await screen.findByRole('button', { name: 'Was applying when last seen' });
    expect(document.querySelector('.pulse')).toBeNull();
    expect(screen.getByText('Was applying')).toBeTruthy();
    await app.user.click(within(places()).getByRole('button', { name: /^Home/ }));
    expect(screen.queryByRole('button', { name: /^Watch / })).toBeNull();
  });

  it('words the filter for what the user stopped', async () => {
    const app = await inApply();
    await app.user.click(screen.getByRole('button', { name: 'State' }));
    const menu = await screen.findByRole('dialog', { name: 'State' });
    expect(await within(menu).findByRole('checkbox', { name: /^Stopped by you/ })).toBeTruthy();
  });

  it('reads a job only when it is opened', async () => {
    const app = await inApply();
    expect(reads(app.engine, 'job')).toHaveLength(0);
    await open(app, /UI Engineer at Harbor Co/);
    expect(reads(app.engine, 'job').length).toBeGreaterThan(0);
    expect(pane().getByRole('heading', { name: 'UI Engineer' })).toBeTruthy();
    expect(reads(app.engine, 'picture')).toHaveLength(0);
  });

  it('says why nothing is running', async () => {
    await inApply({ apply: { held: 'Claude is over its limit until 14:00.' } });
    expect(screen.getByText('Claude is over its limit until 14:00.')).toBeTruthy();
  });

  it('says what must be done first and takes the user there', async () => {
    const app = await inApply({ apply: { missing: ['profile', 'resume'] } });
    await app.user.click(screen.getByRole('button', { name: 'Set up profile' }));
    expect(await screen.findByRole('dialog', { name: 'Settings' })).toBeTruthy();
  });

  it('invites links when there are none', async () => {
    const app = await inApply({ apply: { jobs: [] } });
    expect(screen.getByRole('heading', { name: 'Paste links to jobs you want' })).toBeTruthy();
    await app.user.click(
      within(document.querySelector<HTMLElement>('.first')!).getByRole('button'),
    );
    expect(await screen.findByRole('dialog', { name: 'Add links' })).toBeTruthy();
  });

  it('says when nothing matches, and clears', async () => {
    const app = await inApply();
    await app.user.type(screen.getByRole('searchbox', { name: 'Search jobs' }), 'zzz');
    await screen.findByRole('heading', { name: 'No jobs match' });
  });

  it('draws short cards and one sheet on a phone', async () => {
    const app = await inApply({ device: PHONE }, 390);
    expect(screen.queryByRole('table')).toBeNull();
    await app.user.click(screen.getByRole('button', { name: 'Sort and filter' }));
    const sheet = await screen.findByRole('dialog', { name: 'Sort and filter' });
    const folds = [...sheet.querySelectorAll('summary span:first-child')];
    expect(folds.map((e) => e.textContent)).toEqual([
      'Company',
      'State',
      'Added',
      'Updated',
      'More filters',
    ]);
    await app.user.selectOptions(within(sheet).getByRole('combobox', { name: 'Sort' }), 'job:0');
    await waitFor(() => expect(asked(app.engine).sort).toEqual({ by: 'job', down: false }));
  });

  it('still reads the saved copy on a phone, with changes off', async () => {
    const app = await inApply({ device: PHONE }, 390);
    app.engine.stop();
    app.engine.changed();
    await screen.findByText(/Your Mac is not answering/);
    expect(screen.getByText('UI Engineer')).toBeTruthy();
    expect(screen.getByRole<HTMLButtonElement>('button', { name: 'Start 1' }).disabled).toBe(true);
  });
});

describe('watching', () => {
  const watch = async (app: App) => {
    await app.user.click(screen.getByRole('button', { name: 'Applying to Lumen Labs, watch it' }));
    return screen.findByRole('dialog', { name: 'Live view' });
  };

  it('shows the sentence, the actions with their answers, and asks for a picture once', async () => {
    const app = await inApply();
    await watch(app);
    await pane().findByText('The second page asks where you live.');
    expect(pane().getByText('Filled First name, Email and 4 more')).toBeTruthy();
    expect(pane().getByText('Sam Quill')).toBeTruthy();
    await pane().findByRole('img', { name: /^The page now/ });
    await new Promise((r) => setTimeout(r, 1100));
    expect(reads(app.engine, 'live').length).toBeGreaterThan(1);
    expect(reads(app.engine, 'live_picture')).toHaveLength(1);
  });

  it('says it is opening the page until there is a picture', async () => {
    const app = await inApply({ apply: { live: { picture: 0 } } });
    await watch(app);
    expect(await pane().findByText('Opening the page')).toBeTruthy();
  });

  const made = () => pane().findByRole('img', { name: 'The resume made for this job' });

  it('says the resume is being made while there is nothing to show', async () => {
    const live = { picture: 0, busy: { what: 'resume', seconds: 2 } } as const;
    const app = await inApply({ apply: { live } });
    await watch(app);
    expect(await pane().findByText('Making the resume')).toBeTruthy();
    expect(reads(app.engine, 'resume_drawing')).toHaveLength(0);
  });

  it('shows the finished resume, as a picture and never as markup, until there is a page', async () => {
    const app = await inApply({ apply: { live: { picture: 0, resumeDrawing: true } } });
    await watch(app);
    const img = await made();
    expect(img.getAttribute('src')).toBe(
      `data:image/svg+xml;charset=utf-8,${encodeURIComponent(DRAWING)}`,
    );
    expect(dialog().querySelector('svg[viewBox="0 0 210 297"]')).toBeNull();
    expect(pane().queryByRole('radiogroup', { name: 'Screen' })).toBeNull();
    expect(reads(app.engine, 'resume_drawing')).toHaveLength(1);
  });

  it('shows the page once there is one, with the resume a press away', async () => {
    const app = await inApply({ apply: { live: { resumeDrawing: true } } });
    await watch(app);
    await pane().findByRole('img', { name: /^The page now/ });
    await app.user.click(pane().getByRole('radio', { name: 'Resume' }));
    await made();
    expect(pane().queryByRole('img', { name: /^The page now/ })).toBeNull();
    await app.user.click(pane().getByRole('radio', { name: 'Page' }));
    await pane().findByRole('img', { name: /^The page now/ });
  });

  it('enlarges the resume inside the live view, and goes back to watching', async () => {
    const app = await inApply({ apply: { live: { resumeDrawing: true } } });
    await watch(app);
    await app.user.click(await pane().findByRole('radio', { name: 'Resume' }));
    const press = () => pane().findByRole('button', { name: 'Enlarge the picture of the resume' });
    await app.user.click(await press());
    expect(pane().getByRole('img', { name: 'Resume for this job' })).toBeTruthy();
    expect(pane().queryByText('AI cost')).toBeNull();
    await app.user.click(button('Back'));
    await pane().findByText('AI cost');
    await app.user.click(await press());
    await app.user.keyboard('{Escape}');
    await pane().findByText('AI cost');
    expect(screen.getByRole('dialog', { name: 'Live view' })).toBeTruthy();
  });

  it('stops the keyboard once on the resume, on what enlarges it', async () => {
    const app = await inApply({ apply: { live: { picture: 0, resumeDrawing: true } } });
    await watch(app);
    const press = await pane().findByRole('button', { name: 'Enlarge the picture of the resume' });
    const box = pane().getByRole('group', { name: 'Resume' });
    const stops: Element[] = [];
    for (let n = 0; n < 12; n++) {
      await app.user.tab();
      if (box.contains(document.activeElement)) stops.push(document.activeElement!);
    }
    expect(new Set(stops)).toEqual(new Set([press]));
  });

  it('shows what the attempt has cost so far as an estimate, between time and page', async () => {
    const app = await inApply({ apply: { live: { usd: 0.1234 } } });
    await watch(app);
    await pane().findByText('The second page asks where you live.');
    const meters = [...dialog().querySelectorAll('.meters > span:not(.grow)')];
    expect(meters.map((m) => m.textContent)).toEqual(['Time0:42', 'AI costAbout $0.12', 'Page2']);
  });

  it('says a cost under one cent is that, and not that it is about nothing', async () => {
    const app = await inApply({ apply: { live: { usd: 0.0037 } } });
    await watch(app);
    expect((await pane().findByText('AI cost')).parentElement!.textContent).toBe(
      'AI costUnder $0.01',
    );
  });

  it('says the cost is not known yet rather than nothing', async () => {
    const app = await inApply({ apply: { live: { usd: null } } });
    await watch(app);
    await pane().findByText('AI cost');
    expect(pane().getByText('Not known yet')).toBeTruthy();
    expect(dialog().textContent).not.toContain('$0.00');
  });

  it.each([
    ['thinking', 18, 'Thinking, 18 s'],
    ['page', 7, 'Waiting for the page, 7 s'],
    ['mail', 20, 'Waiting for a mail, 20 s'],
    ['reading', 9, 'Reading the posting, 9 s'],
    ['resume', 30, 'Resume is writing, 30 s'],
    ['page', 5, 'Waiting for the page, 5 s'],
    ['thinking', 75, 'Thinking, 1 min 15 s'],
  ] as const)('ends the steps with what %s has waited %i s for', async (what, seconds, line) => {
    const app = await inApply({ apply: { live: { busy: { what, seconds } } } });
    await watch(app);
    const said = await pane().findByText(line);
    const steps = dialog().querySelector('.livesteps')!;
    expect(steps.lastElementChild).toBe(said);
    // It counts up every second, which a screen reader must not read out.
    expect(said.closest('[aria-live], [role="status"], [role="log"]')).toBeNull();
  });

  it('says nothing of a wait under five seconds, and keeps the line’s place', async () => {
    const app = await inApply({ apply: { live: { busy: { what: 'thinking', seconds: 4 } } } });
    await watch(app);
    await pane().findByText('Chose India');
    expect(pane().queryByText(/^Thinking/)).toBeNull();
    expect(dialog().querySelector('.livesteps > .busy')!.textContent).toBe('');
  });

  it('keeps the newest step in sight as the phone is turned, until the user scrolls up', async () => {
    const app = await inApply();
    await watch(app);
    await pane().findByText('Chose India');
    const steps = dialog().querySelector<HTMLElement>('.livesteps')!;
    const size = (width: number, height: number, all: number) => {
      const of = { clientWidth: width, clientHeight: height, scrollHeight: all };
      for (const [name, value] of Object.entries(of))
        Object.defineProperty(steps, name, { value, configurable: true });
    };
    size(360, 300, 900);
    steps.scrollTop = 600;
    fireEvent.scroll(steps);
    // Turned: the browser moves the list by itself, which is not the user reading back.
    size(280, 150, 1200);
    steps.scrollTop = 0;
    fireEvent.scroll(steps);
    expect(steps.scrollTop).toBe(1200);
    steps.scrollTop = 200;
    fireEvent.scroll(steps);
    expect(steps.scrollTop).toBe(200);
    // Read back by the user: turning it again leaves them where they are.
    size(360, 300, 900);
    fireEvent.scroll(steps);
    expect(steps.scrollTop).toBe(200);
  });

  it('stops the job', async () => {
    const app = await inApply();
    await watch(app);
    await app.user.click(await pane().findByRole('button', { name: 'Stop' }));
    await waitFor(() => expect(named(app.engine, 'stop')).toEqual([{ id: 'run' }]));
  });

  it('says it may be sent once the last button was pressed', async () => {
    const app = await inApply({ apply: { live: { clicked: true } } });
    await watch(app);
    await app.user.click(await pane().findByRole('button', { name: 'Stop, it may be sent' }));
    const ask = await screen.findByRole('dialog', { name: 'Stop after sending?' });
    expect(named(app.engine, 'stop')).toEqual([]);
    await app.user.click(within(ask).getByRole('button', { name: 'Stop it' }));
    await waitFor(() => expect(named(app.engine, 'stop')).toEqual([{ id: 'run' }]));
  });

  it('has a bar on other screens that opens the same', async () => {
    const app = await inApply();
    expect(screen.queryByRole('button', { name: /^Watch Frontend/ })).toBeNull();
    await app.user.click(within(places()).getByRole('button', { name: /^Home/ }));
    await app.user.click(
      screen.getByRole('button', { name: 'Watch Frontend Engineer at Lumen Labs' }),
    );
    expect(await screen.findByRole('dialog', { name: 'Live view' })).toBeTruthy();
  });
});

describe('the full page', () => {
  async function page(app: App, name: RegExp) {
    await open(app, name);
    await app.user.click(pane().getByRole('button', { name: 'Open full page' }));
    await screen.findByRole('tablist');
  }

  it('shows the resume made for the job, and enlarges it', async () => {
    const jobs = applyJobs();
    jobs.find((j) => j.row.id === 'review')!.detail.resumeDrawing = true;
    const app = await inApply({ apply: { jobs } });
    await page(app, /UI Engineer at Harbor Co/);
    const press = await screen.findByRole('button', { name: 'Enlarge the picture of the resume' });
    expect(press.querySelector('img')!.getAttribute('src')).toContain('data:image/svg+xml');
    await app.user.click(press);
    const large = await screen.findByRole('dialog', { name: 'Resume for this job' });
    expect(large.classList.contains('wide')).toBe(true);
    const img = within(large).getByRole('img', { name: 'Resume for this job' });
    expect(img.style.width).toBe('');
  });

  it('opens the resume on a phone fitted to the screen, so that it reads from the start', async () => {
    const jobs = applyJobs();
    jobs.find((j) => j.row.id === 'review')!.detail.resumeDrawing = true;
    const app = await inApply({ device: PHONE, apply: { jobs } }, 390);
    await page(app, /UI Engineer at Harbor Co/);
    await app.user.click(
      await screen.findByRole('button', { name: 'Enlarge the picture of the resume' }),
    );
    const large = await screen.findByRole('dialog', { name: 'Resume for this job' });
    expect(within(large).getByRole('img').style.width).toBe('');
  });

  it('asks for no picture of a resume where there is none', async () => {
    const app = await inApply();
    await page(app, /UI Engineer at Harbor Co/);
    await settle();
    expect(reads(app.engine, 'resume_drawing')).toHaveLength(0);
  });

  it('has three tabs, and Back returns to the row', async () => {
    const app = await inApply();
    await page(app, /UI Engineer at Harbor Co/);
    expect(screen.getAllByRole('tab').map((t) => t.textContent)).toEqual([
      'Job',
      'Attempts',
      'Messages',
    ]);
    expect(screen.getByRole('heading', { level: 1, name: 'Harbor Co' })).toBeTruthy();
    for (const name of ['Timeline', 'How you fit', 'What it was told', 'The job', 'Facts'])
      expect(
        screen.getByRole(name === 'Facts' ? 'complementary' : 'region', { name }),
      ).toBeTruthy();
    await app.user.click(screen.getByRole('button', { name: 'Back to Auto Apply' }));
    await waitFor(() => expect(document.activeElement?.textContent).toContain('UI Engineer'));
  });

  it('says an applied job’s confirmation once, with its reference, and opens the posting', async () => {
    const said = 'Thank you. We have received your application.';
    const jobs = [
      applyJob(
        { id: 'a', state: 'applied', title: 'UI', company: 'Acme', line: `“${said}”` },
        {
          confirmation: said,
          reference: 'REF-204',
          timeline: [{ at: '2026-12-26T09:42', text: `Sent: “${said}”` }],
          link: 'https://jobs.acme.example/1',
        },
      ),
    ];
    const app = await inApply({ apply: { jobs } });
    const opened = vi.spyOn(window, 'open').mockReturnValue(null);
    await page(app, /UI at Acme/);
    expect(document.body.textContent!.split(said)).toHaveLength(2);
    expect(screen.getByText('REF-204')).toBeTruthy();
    expect(screen.getByText('Sent, and the site confirmed it')).toBeTruthy();
    await app.user.click(screen.getByRole('button', { name: 'Open the posting' }));
    expect(opened).toHaveBeenCalledWith(
      'https://jobs.acme.example/1',
      '_blank',
      'noopener,noreferrer',
    );
    opened.mockRestore();
  });

  it('says whose page leads only where the job board differs', async () => {
    const app = await inApply();
    await page(app, /UI Engineer at Harbor Co/);
    expect(
      screen.getByText("The company's own page leads. Where the job board differs:"),
    ).toBeTruthy();
  });

  it('corrects the company', async () => {
    const app = await inApply();
    await page(app, /UI Engineer at Harbor Co/);
    await app.user.click(screen.getByRole('button', { name: 'Correct the name' }));
    const field = screen.getByRole('textbox', { name: 'Company name' });
    await app.user.clear(field);
    await app.user.type(field, 'Harbour Company{Enter}');
    await waitFor(() =>
      expect(named(app.engine, 'company_save')).toEqual([
        { id: 'review', company: 'Harbour Company' },
      ]),
    );
  });

  it('keeps each page its pictures, actions and answers, read when the tab is shown', async () => {
    const app = await inApply();
    await page(app, /UI Engineer at Harbor Co/);
    expect(reads(app.engine, 'picture')).toHaveLength(0);
    await app.user.click(screen.getByRole('tab', { name: 'Attempts' }));
    const first = await screen.findByRole('button', {
      name: 'Enlarge the picture of page 2, after filling',
    });
    // A small one for each page, then the chosen page before and after.
    const sent = () =>
      reads(app.engine, 'picture').map((c) => (c.params as { input: unknown }).input);
    await waitFor(() => expect(sent()).toContainEqual({ id: 'review', page: 1, after: true }));
    expect(sent()).toContainEqual({ id: 'review', page: 2, after: false });
    await waitFor(() => expect(document.querySelectorAll('.pg .thumb img')).toHaveLength(2));
    await app.user.click(first);
    expect(first.getAttribute('aria-pressed')).toBe('true');
    expect(screen.getByText('Usual answer')).toBeTruthy();
    expect(screen.getByText('Ticked')).toBeTruthy();
    expect(screen.getByText('Chose India')).toBeTruthy();
    await app.user.click(screen.getByRole('button', { name: /About you$/ }));
    expect(screen.getByText('Sam Quill', { selector: '.answers .sel' })).toBeTruthy();
  });

  it('counts the pages of a second attempt from one, and still asks for its own pictures', async () => {
    const first = applyAttempt();
    const second = applyAttempt({
      number: 2,
      pages: first.pages.map((p) => ({ ...p, number: p.number + 2 })),
    });
    const jobs = [
      applyJob({ id: 'a', stop: 'stuck', title: 'UI', company: 'Acme' }, { attempts: [second] }),
    ];
    const app = await inApply({ apply: { jobs } });
    await page(app, /UI at Acme/);
    await app.user.click(screen.getByRole('tab', { name: 'Attempts' }));
    await screen.findByRole('button', { name: 'Enlarge the picture of page 2, after filling' });
    expect(screen.getByText('1. About you')).toBeTruthy();
    const sent = reads(app.engine, 'picture').map((c) => (c.params as { input: unknown }).input);
    expect(sent).toContainEqual({ id: 'a', page: 4, after: true });
  });

  const HINT = 'Say what you know or what you want done. Your message is enough.';
  const TELL = 'Tell Talaria what to do about this job';

  it.each([
    ['ready', { state: 'ready' }, TELL],
    ['queued', { state: 'queued' }, TELL],
    ['running', { state: 'running' }, 'Tell it something before its next step'],
    ['applied', { state: 'applied' }, TELL],
    ['stopped', { stop: 'closed' }, TELL],
    ['stopped by you', { state: 'ready', again: true }, TELL],
  ] as const)(
    'takes a message on a job that is %s, in its window and on its page',
    async (_, parts, placeholder) => {
      const jobs = [applyJob({ id: 'a', title: 'UI', company: 'Acme', ...parts })];
      const app = await inApply({ apply: { jobs } });
      await open(app, /UI at Acme/);
      const box = () => screen.getByRole<HTMLTextAreaElement>('textbox', { name: 'Message' });
      expect(box().placeholder).toBe(placeholder);
      await app.user.click(button('Open full page'));
      await app.user.click(await screen.findByRole('tab', { name: 'Messages' }));
      expect(box().placeholder).toBe(placeholder);
      expect(screen.getByText(HINT)).toBeTruthy();
    },
  );
});

describe('messages', () => {
  type Parts = Partial<Parameters<typeof applyJob>[0]>;
  type Detail = Parameters<typeof applyJob>[1];
  async function talk(parts: Parts = {}, detail: Detail = {}, apply: FakeOptions['apply'] = {}) {
    const jobs = [
      applyJob({ id: 'a', title: 'UI', company: 'Acme', ...parts }, { attempts: [], ...detail }),
    ];
    const app = await inApply({ apply: { jobs, ...apply } });
    await open(app, /UI at Acme/);
    return app;
  }
  const box = () => pane().getByRole<HTMLTextAreaElement>('textbox', { name: 'Message' });
  const thread = () => [...dialog().querySelectorAll('.chat p')].map((p) => p.textContent);
  const offered = () =>
    [...dialog().querySelectorAll('.suggest button')].map((b) => b.textContent?.trim());
  const told = (app: App) => named(app.engine, 'tell');
  async function say(app: App, text: string) {
    await app.user.type(box(), text);
    await app.user.click(button('Send'));
  }
  const said = (n: number) =>
    Array.from({ length: n }, (_, i) => ({
      at: '2026-12-26T09:40',
      you: i % 2 === 0,
      text: `Line ${i + 1}`,
      asks: null,
    }));

  it('sends, says that it is being read, then shows what came of it', async () => {
    const app = await talk({ stop: 'stuck' }, {}, { slow: true });
    await say(app, 'Type the date as 1 February');
    await waitFor(() => expect(thread()).toEqual(['Type the date as 1 February']));
    expect(box().value).toBe('');
    const reading = pane().getByText('Reading your message');
    expect(reading.getAttribute('role')).toBe('status');
    app.engine.apply.read('a');
    app.engine.changed();
    await waitFor(() =>
      expect(thread()).toEqual([
        'Type the date as 1 February',
        'It is first in the queue, with that.',
      ]),
    );
    expect(pane().queryByText('Reading your message')).toBeNull();
  });

  it('keeps what was typed when sending failed', async () => {
    const app = await talk({ stop: 'stuck' });
    app.engine.refuse('module_act', 'Talaria is busy.');
    await say(app, 'Try the other button');
    await settle();
    expect(box().value).toBe('Try the other button');
    expect(thread()).toEqual([]);
  });

  it.each([
    ['Yes', 'Applying a second time, as you asked. It is first in the queue.'],
    ['No', 'Left as it is.'],
  ])('answers a question for a second application with %s', async (word, then) => {
    const app = await talk({ state: 'applied' });
    await say(app, 'Can you redo this one?');
    await waitFor(() =>
      expect(thread().at(-1)).toBe('It has been sent already. Should I apply a second time?'),
    );
    expect(offered()).toEqual(['Yes', 'No']);
    await app.user.click(button(word));
    await waitFor(() => expect(thread().slice(-2)).toEqual([word, then]));
    expect(told(app).at(-1)).toEqual({ id: 'a', text: word });
    expect(offered()).not.toContain('Yes');
  });

  it('sends a quick choice without touching what is being typed', async () => {
    const app = await talk({ state: 'ready' });
    expect(offered()).toEqual(['Ask me before you submit', 'Use my general resume']);
    await app.user.type(box(), 'half a thought');
    await app.user.click(button('Ask me before you submit'));
    await waitFor(() => expect(offered()).toEqual(['Use my general resume']));
    await app.user.click(button('Use my general resume'));
    await waitFor(() => expect(offered()).toEqual([]));
    expect(told(app)).toEqual([
      { id: 'a', text: 'Ask me before you submit' },
      { id: 'a', text: 'Use my general resume' },
    ]);
    expect(box().value).toBe('half a thought');
  });

  it.each([
    ['running', { state: 'running' }],
    ['applied', { state: 'applied' }],
    ['stopped', { stop: 'closed' }],
    ['already set so', { state: 'ready', review: true, resume: 'r1' }],
  ] as const)('offers no quick choice on a job that is %s', async (_, parts) => {
    await talk(parts);
    expect(box()).toBeTruthy();
    expect(offered()).toEqual([]);
  });

  it('shows the newest four in the window and all of them on the page', async () => {
    const app = await talk({ stop: 'stuck' }, { messages: said(6) });
    expect(thread()).toEqual(['Line 3', 'Line 4', 'Line 5', 'Line 6']);
    await app.user.click(button('All 6 messages'));
    const tab = await screen.findByRole('tab', { name: 'Messages' });
    expect(tab.getAttribute('aria-selected')).toBe('true');
    expect(document.querySelectorAll('.chat p')).toHaveLength(6);
  });

  it.each([
    ['keeps a new message in sight', 390, 60],
    ['leaves alone a user who scrolled up', 700, 0],
  ])('%s', async (_, bottom, moved) => {
    const app = await talk({ state: 'running' }, { messages: said(1) });
    const body = dialog().querySelector<HTMLElement>('.mbody')!;
    body.style.overflowY = 'auto';
    Object.defineProperty(body, 'scrollTop', { value: 0, writable: true });
    const rect = (top: number, end: number) => ({ top, bottom: end }) as DOMRect;
    body.getBoundingClientRect = () => rect(0, 400);
    const messages = dialog().querySelector<HTMLElement>('.messages')!;
    // Each further message pushes the end of the talk 70 down.
    messages.getBoundingClientRect = () =>
      rect(0, bottom + 70 * (messages.querySelectorAll('.chat li').length - 1));
    app.engine.apply.say('a', 'I clicked the apply link.');
    app.engine.changed();
    await waitFor(() => expect(thread()).toHaveLength(2));
    await settle();
    expect(body.scrollTop).toBe(moved);
  });
});

describe('adding links', () => {
  async function form(app: App) {
    await app.user.click(screen.getByRole('button', { name: /^(New|Add links)$/ }));
    const menu = screen.queryByRole('menu') ?? screen.queryByRole('dialog', { name: 'New' });
    if (menu) await app.user.click(within(menu).getByText('Add links'));
    return screen.findByRole('dialog', { name: 'Add links' });
  }

  it('takes any number of links, with a resume and a review', async () => {
    const app = await inApply({}, 390);
    await form(app);
    const box = pane().getByRole('textbox', { name: 'Links' });
    await app.user.type(box, 'https://a.example/1 and https://b.example/2');
    await app.user.click(pane().getByRole('switch', { name: 'Review before sending' }));
    const resume = pane().getByRole('combobox', { name: 'Resume' });
    expect([...resume.querySelectorAll('option')][0]!.textContent).toBe('Best match first');
    await app.user.selectOptions(resume, 'Frontend');
    await app.user.click(button('Add 2 links'));
    await screen.findByText('Added 2 links.');
    expect(named(app.engine, 'add')).toEqual([
      {
        links: 'https://a.example/1 and https://b.example/2',
        review: true,
        tailor: false,
        resume: 'r2',
        start: false,
      },
    ]);
  });

  it('offers to tailor only while Resume could', async () => {
    const app = await inApply({}, 390);
    await form(app);
    expect(pane().queryByRole('switch', { name: 'Tailor the resume' })).toBeNull();
  });

  it('says why Resume cannot tailor instead of offering it', async () => {
    const why = 'Add an AI connection in Settings, AI.';
    const app = await inApply(
      { modules: ['apply', 'resume'], apply: { tailoring: true }, resume: { missing: why } },
      390,
    );
    await form(app);
    expect(pane().queryByRole('switch', { name: 'Tailor the resume' })).toBeNull();
    expect(pane().getByText(`No tailoring: ${why}`)).toBeTruthy();
  });

  it('takes up what Resume says when only Resume has changed', async () => {
    const resume: { missing?: string } = {};
    const app = await inApply(
      { modules: ['apply', 'resume'], apply: { tailoring: true }, resume },
      390,
    );
    await form(app);
    resume.missing = 'Add an AI connection in Settings, AI.';
    app.engine.changed(['resume']);
    expect(await pane().findByText(`No tailoring: ${resume.missing}`)).toBeTruthy();
  });

  it('tailors when asked, unless a resume of the user is chosen', async () => {
    const app = await inApply({ apply: { tailoring: true } }, 390);
    await form(app);
    await app.user.type(pane().getByRole('textbox', { name: 'Links' }), 'https://a.example/1');
    const resume = pane().getByRole('combobox', { name: 'Resume' });
    expect(resume.querySelector('option')!.textContent).toBe('From Resume');
    await app.user.click(pane().getByRole('switch', { name: 'Tailor the resume' }));
    await app.user.selectOptions(resume, 'Frontend');
    expect(pane().queryByRole('switch', { name: 'Tailor the resume' })).toBeNull();
    await app.user.selectOptions(resume, '');
    await app.user.click(button('Add 1 link'));
    await screen.findByText('Added 1 link.');
    expect(named(app.engine, 'add')).toEqual([
      { links: 'https://a.example/1', review: false, tailor: true, resume: null, start: false },
    ]);
  });

  it('puts each pasted link on a line of its own', async () => {
    const app = await inApply({}, 390);
    await form(app);
    const box = pane().getByRole<HTMLTextAreaElement>('textbox', { name: 'Links' });
    await app.user.click(box);
    await app.user.paste('https://a.example/1');
    await app.user.paste('https://b.example/2');
    expect(box.value).toBe('https://a.example/1\nhttps://b.example/2\n');
  });

  it('keeps what was pasted when closed, and says why nothing was added', async () => {
    const app = await inApply({}, 390);
    await form(app);
    await app.user.click(button('Add links'));
    expect(pane().getByRole('alert').textContent).toContain('Paste at least one link.');
    await app.user.type(pane().getByRole('textbox', { name: 'Links' }), 'no link here');
    await app.user.click(button('Close'));
    await settle();
    await form(app);
    expect(pane().getByRole<HTMLTextAreaElement>('textbox', { name: 'Links' }).value).toBe(
      'no link here',
    );
    await app.user.click(button('Add links'));
    expect((await pane().findByRole('alert')).textContent).toContain('There is no link in that.');
  });
});

describe('what was pasted', () => {
  it('marks each line, counts only the new, and can start them', async () => {
    const jobs = [
      applyJob(
        { id: 'done', state: 'applied', title: 'UI', company: 'Acme' },
        { link: 'https://a.example/1' },
      ),
    ];
    const app = await inApply({ apply: { jobs } });
    await app.user.click(screen.getByRole('button', { name: 'Add links' }));
    await screen.findByRole('dialog', { name: 'Add links' });
    await app.user.type(
      pane().getByRole('textbox', { name: 'Links' }),
      'https://a.example/1{Enter}https://b.example/2{Enter}https://b.example/2{Enter}hello',
    );
    const list = await pane().findByRole('list', { name: 'What was pasted' });
    await waitFor(() =>
      expect([...list.querySelectorAll('.pmark')].map((m) => m.textContent)).toEqual([
        'Already here',
        'New',
        'Already here',
        'Not a link',
      ]),
    );
    expect(within(list).getByRole('button', { name: 'Same as UI at Acme, applied' })).toBeTruthy();
    await app.user.click(pane().getByRole('radio', { name: /^Start now/ }));
    await app.user.click(button('Add and start 1 link'));
    await waitFor(() =>
      expect((named(app.engine, 'add')[0] as { start: boolean }).start).toBe(true),
    );
  });
});

describe('counting links', () => {
  it('counts a link pasted twice once, whatever punctuation follows it', async () => {
    const app = await inApply({}, 390);
    await app.user.click(screen.getByRole('button', { name: /^(New|Add links)$/ }));
    const menu = screen.queryByRole('menu') ?? screen.queryByRole('dialog', { name: 'New' });
    if (menu) await app.user.click(within(menu).getByText('Add links'));
    await screen.findByRole('dialog', { name: 'Add links' });
    await app.user.type(
      pane().getByRole('textbox', { name: 'Links' }),
      '(https://a.example/1), then https://a.example/1.',
    );
    expect(button('Add 1 link')).toBeTruthy();
  });
});

describe('the questions', () => {
  const questions = /^2 questions/;

  it('lists each once with the jobs that wait, the suggestion filled in', async () => {
    const app = await inApply();
    await open(app, questions);
    const notice = pane().getByRole<HTMLInputElement>('textbox', {
      name: 'What is your notice period?',
    });
    expect(notice.value).toBe('15 days');
    expect(dialog().textContent).toContain(
      'For Product Engineer at Fernhill and Web Developer at Copperfield',
    );
    expect(pane().getByText('Replaces 30 days with 15 days.')).toBeTruthy();
    expect(pane().getByRole('radiogroup', { name: 'Can you move to Bengaluru?' })).toBeTruthy();
    expect(footer()).toEqual(['Send answers']);
  });

  it('is opened from Home', async () => {
    const app = await renderApp({ modules: ['apply'] });
    await app.user.click(
      waitingList().getByRole('button', { name: 'Answer: Jobs are waiting for your answers' }),
    );
    await screen.findByRole('dialog', { name: '2 questions' });
    expect(await pane().findByRole('textbox', { name: /notice period/ })).toBeTruthy();
  });

  it('sends answers with where each goes', async () => {
    const app = await inApply();
    await open(app, questions);
    await app.user.click(pane().getByRole('radio', { name: 'Yes' }));
    await app.user.selectOptions(
      pane().getByRole('combobox', { name: 'Keep the answer to What is your notice period?' }),
      'This job only',
    );
    expect(pane().queryByText(/^Replaces/)).toBeNull();
    await app.user.click(button('Send answers'));
    await waitFor(() =>
      expect(named(app.engine, 'answer')).toEqual([
        {
          answers: [
            { id: 'notice', value: '15 days', scope: 'job' },
            { id: 'relocate', value: 'Yes', scope: 'company' },
          ],
        },
      ]),
    );
    await screen.findByText('Answers sent.');
  });

  it('sends what is answered and stays for the rest', async () => {
    const app = await inApply();
    await open(app, questions);
    await app.user.click(button('Send answers'));
    await waitFor(() => expect(pane().queryByRole('textbox')).toBeNull());
    expect(named(app.engine, 'answer')).toEqual([
      { answers: [{ id: 'notice', value: '15 days', scope: 'profile' }] },
    ]);
    expect(pane().getByRole('radiogroup', { name: 'Can you move to Bengaluru?' })).toBeTruthy();
  });

  it('keeps the focus inside when what had it is answered and goes', async () => {
    const app = await inApply();
    await open(app, questions);
    const notice = pane().getByRole('textbox', { name: /notice period/ });
    await app.user.click(notice);
    await app.user.keyboard('{Meta>}{Enter}{/Meta}');
    await waitFor(() => expect(pane().queryByRole('textbox')).toBeNull());
    await waitFor(() => expect(dialog().contains(document.activeElement)).toBe(true));
  });

  it('keeps the focus inside when a later read takes away what had it', async () => {
    const app = await inApply();
    await open(app, questions);
    await app.user.click(pane().getByRole('textbox', { name: /notice period/ }));
    app.engine.apply.act('answer', {
      answers: [{ id: 'notice', value: '7 days', scope: 'profile' }],
    });
    app.engine.changed();
    await waitFor(() => expect(pane().queryByRole('textbox')).toBeNull());
    await waitFor(() => expect(dialog().contains(document.activeElement)).toBe(true));
  });

  it('offers to keep an answer for one company only when one company asks', async () => {
    const app = await inApply();
    await open(app, questions);
    const scopes = (question: string) =>
      [
        ...pane()
          .getByRole('combobox', { name: `Keep the answer to ${question}` })
          .querySelectorAll('option'),
      ].map((o) => o.textContent);
    expect(scopes('What is your notice period?')).toEqual(['Your profile', 'This job only']);
    expect(scopes('Can you move to Bengaluru?')).toContain('This company');
  });

  it('says so when nothing is answered', async () => {
    const app = await inApply();
    await open(app, questions);
    await app.user.clear(pane().getByRole('textbox', { name: /notice period/ }));
    await app.user.click(button('Send answers'));
    expect(pane().getByRole('alert').textContent).toContain('Answer at least one question.');
    expect(named(app.engine, 'answer')).toEqual([]);
  });

  it('keeps drafts after closing, also for the job that asks', async () => {
    const app = await inApply();
    await open(app, questions);
    const notice = () => pane().getByRole<HTMLInputElement>('textbox', { name: /notice period/ });
    await app.user.clear(notice());
    await app.user.type(notice(), '7 days');
    await app.user.click(button('Close'));
    await settle();
    await open(app, /Web Developer at Copperfield/);
    expect(notice().value).toBe('7 days');
  });

  it('moves to the next field on Return, and sends on Command Return', async () => {
    const app = await inApply({
      apply: {
        jobs: applyJobs(),
        questions: [
          {
            id: 'a',
            question: 'First?',
            options: [],
            many: false,
            suggested: null,
            scope: 'profile',
            now: null,
            jobs: ['q1'],
          },
          {
            id: 'b',
            question: 'Second?',
            options: [],
            many: false,
            suggested: null,
            scope: 'profile',
            now: null,
            jobs: ['q1'],
          },
        ],
      },
    });
    await open(app, /^2 questions/);
    await app.user.click(pane().getByRole('textbox', { name: 'First?' }));
    await app.user.keyboard('one{Enter}two');
    expect(named(app.engine, 'answer')).toEqual([]);
    await app.user.keyboard('{Meta>}{Enter}{/Meta}');
    await waitFor(() => expect(named(app.engine, 'answer')).toHaveLength(1));
  });

  it('takes several options where the form does, and a long list as a select', async () => {
    const q = { suggested: null, scope: 'profile' as const, now: null, jobs: ['q1'] };
    const app = await inApply({
      apply: {
        jobs: applyJobs(),
        questions: [
          { ...q, id: 'a', question: 'Which tools?', options: ['Git', 'Docker'], many: true },
          {
            ...q,
            id: 'b',
            question: 'Which city?',
            options: ['A', 'B', 'C', 'D', 'E', 'F', 'G'],
            many: false,
          },
        ],
      },
    });
    await open(app, /^2 questions/);
    await app.user.click(pane().getByRole('button', { name: 'Git' }));
    await app.user.click(pane().getByRole('button', { name: 'Docker' }));
    await app.user.selectOptions(pane().getByRole('combobox', { name: 'Which city?' }), 'C');
    await app.user.click(button('Send answers'));
    await waitFor(() =>
      expect(named(app.engine, 'answer')).toEqual([
        {
          answers: [
            { id: 'a', value: 'Git\nDocker', scope: 'profile' },
            { id: 'b', value: 'C', scope: 'profile' },
          ],
        },
      ]),
    );
  });
});

describe('a job', () => {
  const at = async (name: RegExp, options: FakeOptions = {}, width = 1440) => {
    const app = await inApply(options, width);
    await open(app, name);
    return app;
  };
  const done = async (app: App, name: string, input: unknown, press: string) => {
    await app.user.click(button(press));
    await waitFor(() => expect(named(app.engine, name)).toEqual([input]));
  };

  it('with questions is answered where it is', async () => {
    const app = await at(/Web Developer at Copperfield/);
    expect(main()!.textContent?.trim()).toBe('Send answers');
    await done(
      app,
      'answer',
      { answers: [{ id: 'notice', value: '15 days', scope: 'profile' }] },
      'Send answers',
    );
  });

  it('with questions counts them and does not repeat one above them', async () => {
    await at(/Product Engineer at Fernhill/);
    const stands = within(pane().getByRole('region', { name: 'Where it stands' }));
    expect(stands.getByRole('heading', { name: 'It needs 2 answers' })).toBeTruthy();
    expect(stands.getByText('Nothing has been sent.')).toBeTruthy();
    expect(stands.queryByText('Needs 2 answers from you')).toBeNull();
  });

  it('to be reviewed is sent only on purpose', async () => {
    const app = await at(/UI Engineer at Harbor Co/);
    expect(main()!.textContent?.trim()).toBe('Send application');
    expect(main()!.dataset.deliberate).toBeDefined();
    await app.user.keyboard('{Enter}');
    expect(named(app.engine, 'send')).toEqual([]);
    await done(app, 'send', { id: 'review' }, 'Send application');
  });

  it.each([
    [/Backend Engineer at Quarry/, 'captcha'],
    [/Platform Engineer at Tidewater/, 'code'],
  ])('stopped at %s opens its page on the Mac', async (name, id) => {
    const app = await at(name);
    expect(main()!.textContent?.trim()).toBe('Open the page');
    await done(app, 'open_browser', { id }, 'Open the page');
    expect(dialog()).toBeTruthy();
    expect(footer()).toContain('Try again');
  });

  it('says which resume goes and why, and opens it on the Mac', async () => {
    const why = 'Not tailored. The page could not be written.';
    const jobs = [
      applyJob(
        { id: 'review', stop: 'review', title: 'UI Engineer', company: 'Harbor Co' },
        { resume: 'Frontend', resumeWhy: why, resumeFile: true, attempts: [] },
      ),
    ];
    const app = await inApply({ apply: { jobs } });
    await open(app, /UI Engineer at Harbor Co/);
    expect(pane().getByText('Frontend')).toBeTruthy();
    expect(pane().getByText(why)).toBeTruthy();
    await app.user.click(button('Open the resume'));
    await waitFor(() => expect(named(app.engine, 'resume_open')).toEqual([{ id: 'review' }]));
    expect(dialog()).toBeTruthy();
  });

  it('offers no opening in the Sandbox, which opens no files', async () => {
    await at(/UI Engineer at Harbor Co/, { engine: { sandbox: true } });
    expect(pane().getByText('General')).toBeTruthy();
    expect(pane().queryByRole('button', { name: 'Open the resume' })).toBeNull();
    expect(pane().getByText('The Sandbox opens no files.')).toBeTruthy();
  });

  it('names the resume on a phone, which cannot open it', async () => {
    await at(/UI Engineer at Harbor Co/, { device: PHONE }, 390);
    expect(pane().getByText('General')).toBeTruthy();
    expect(pane().queryByRole('button', { name: 'Open the resume' })).toBeNull();
  });

  it('with a captcha says on a phone that it needs the Mac', async () => {
    await at(/Backend Engineer at Quarry/, { device: PHONE }, 390);
    expect(pane().queryByRole('button', { name: 'Open the page' })).toBeNull();
    expect(dialog().textContent).toContain('needs your Mac');
  });

  it('that may have gone through asks', async () => {
    const app = await at(/Support Engineer at Bluestem/);
    expect(pane().getByRole('heading', { name: 'Did it go through?' })).toBeTruthy();
    expect(main()!.textContent?.trim()).toBe('It went through');
    expect(footer()).toContain('Try again');
    await done(app, 'mark_applied', { id: 'unclear' }, 'It went through');
    await screen.findByRole('button', { name: 'Undo' });
  });

  it('that is stuck can be told what to do', async () => {
    const app = await at(/Data Engineer at Marlow/);
    expect(footer()).toEqual(['Try again', 'Open the page', 'Open full page']);
    await app.user.click(button('Send'));
    expect(pane().getByRole('alert').textContent).toContain('Say what it should know or do.');
    await app.user.type(
      pane().getByRole('textbox', { name: 'Message' }),
      'Type the date as 1 February',
    );
    await done(app, 'tell', { id: 'stuck', text: 'Type the date as 1 February' }, 'Send');
    await waitFor(() =>
      expect(pane().getByRole<HTMLTextAreaElement>('textbox', { name: 'Message' }).value).toBe(''),
    );
  });

  it('that is ready is started, or set up first', async () => {
    const app = await at(/careers\.alder\.example/, { apply: { tailoring: true } });
    await app.user.click(pane().getByRole('switch', { name: 'Tailor the resume' }));
    await waitFor(() =>
      expect(named(app.engine, 'change')).toEqual([
        { id: 'ready', review: false, tailor: true, resume: null },
      ]),
    );
    await done(app, 'start', { ids: ['ready'] }, 'Start now');
  });

  it('that is queued can be moved back to Ready', async () => {
    const jobs = [applyJob({ id: 'a', title: 'A', company: 'Acme' })];
    const app = await at(/A at Acme/, { apply: { jobs } });
    await done(app, 'stop', { id: 'a' }, 'Move back to Ready');
  });

  it('that is queued can be put first', async () => {
    const jobs = ['a', 'b'].map((id) => applyJob({ id, title: id.toUpperCase(), company: 'Acme' }));
    const app = await at(/B at Acme/, { apply: { jobs } });
    await done(app, 'reorder', place('b', { first: true }), 'Run next');
  });

  it('to be reviewed shows its answers on the page', async () => {
    const app = await at(/UI Engineer at Harbor Co/);
    await app.user.click(button('See the answers'));
    const tab = await screen.findByRole('tab', { name: 'Attempts' });
    expect(tab.getAttribute('aria-selected')).toBe('true');
  });

  it('among rivals is picked', async () => {
    const app = await at(/QA Engineer at Orchard/);
    expect(main()!.textContent?.trim()).toBe('Apply to these');
    await app.user.click(main()!);
    expect(pane().getByRole('alert').textContent).toContain('Pick at least one.');
    await app.user.click(button(/Mobile Engineer/));
    await done(app, 'pick', { company: 'Orchard', keep: ['pick2'] }, 'Apply to 1 job');
  });

  it('in trouble is tried again', async () => {
    const app = await at(/careers\.kite\.example/);
    expect(main()!.textContent?.trim()).toBe('Try again');
    await done(app, 'try_again', { id: 'trouble' }, 'Try again');
  });

  it('not eligible quotes the rule, and can be applied to anyway on purpose', async () => {
    const app = await at(/Staff Engineer at Granite/);
    expect(pane().getByText('You have at least 8 years of experience.')).toBeTruthy();
    expect(main()!.textContent?.trim()).toBe('Apply anyway');
    expect(main()!.dataset.deliberate).toBeDefined();
    await done(app, 'apply_anyway', { id: 'rule' }, 'Apply anyway');
  });

  it.each([
    [/Design Engineer at Pinecrest/, 'The posting is closed'],
    [/Cloud Engineer at Vantage/, 'The company takes no more applications for now'],
    [/API Engineer at Sable/, 'The company says you have already applied'],
    [/Full Stack Engineer at Meadow/, 'Applied'],
  ])('that is over at %s says why and is done with', async (name, words) => {
    await at(name);
    expect(pane().getByRole('heading', { name: words })).toBeTruthy();
    expect(main()!.textContent?.trim()).toBe('Done');
  });

  it('that is the same as another here can be sent all the same, on purpose', async () => {
    const app = await at(/Search Engineer at Sable/);
    expect(
      pane().getByRole('heading', { name: 'You have this posting here already' }),
    ).toBeTruthy();
    expect(main()!.textContent?.trim()).toBe('Done');
    await done(app, 'apply_anyway', { id: 'twin' }, 'Apply anyway');
  });

  it('with no way to apply says so, and can be tried again or looked at', async () => {
    const line = 'The Apply button leads to a site that does not list this job';
    const jobs = [applyJob({ id: 'a', stop: 'no_way', title: 'UI', company: 'Acme', line })];
    const app = await inApply({ apply: { jobs } });
    await unfold(app);
    expect(row(/UI at Acme/).closest('.item')!.textContent).toContain('No way to apply');
    await open(app, /UI at Acme/);
    expect(pane().getByRole('heading', { name: 'There is no way to apply here' })).toBeTruthy();
    expect(pane().getByText(line)).toBeTruthy();
    expect(dialog().querySelector('.standing.bad')).toBeNull();
    expect(footer()).toContain('Try again');
    expect(footer()).not.toContain('Apply anyway');
    expect(button('Open the posting')).toBeTruthy();
    await app.user.click(button('Try again'));
    await waitFor(() => expect(named(app.engine, 'try_again')).toEqual([{ id: 'a' }]));
  });

  it('at a company that takes no more can be tried later', async () => {
    const app = await at(/Cloud Engineer at Vantage/);
    await done(app, 'try_again', { id: 'limit' }, 'Try again');
  });

  it('the user dropped can be taken up again', async () => {
    const app = await at(/Systems Engineer at Juniper/);
    expect(main()!.textContent?.trim()).toBe('Apply after all');
    await done(app, 'try_again', { id: 'dropped' }, 'Apply after all');
  });

  it('can be dropped, removed and its link copied', async () => {
    const app = await at(/Data Engineer at Marlow/);
    const write = vi.spyOn(navigator.clipboard, 'writeText');
    await app.user.click(button('Copy link'));
    expect(write).toHaveBeenCalledWith('https://jobs.northwind.example/roles/482');
    await done(app, 'not_applying', { id: 'stuck' }, 'Not applying');
    await screen.findByRole('button', { name: 'Undo' });
  });

  it('changes nothing while the Mac is away', async () => {
    const app = await inApply({ device: PHONE }, 390);
    await open(app, /Data Engineer at Marlow/);
    app.engine.stop();
    await waitFor(() => expect(button('Try again').matches(':disabled')).toBe(true));
    expect(button('Send').matches(':disabled')).toBe(true);
    expect(button('Not applying').matches(':disabled')).toBe(true);
    expect(button('Remove').matches(':disabled')).toBe(true);
    expect(dialog().textContent).toContain('Changes are off until your Mac answers.');
  });

  it.each([
    [/Design Engineer at Pinecrest/, 'The posting is closed', 'No longer taking applications'],
    [/Data Engineer at Marlow/, 'It could not get through', 'The date field would not take a date'],
  ])('says more under the heading of %s when there is more', async (name, heading, line) => {
    await at(name);
    const stands = within(pane().getByRole('region', { name: 'Where it stands' }));
    expect(stands.getByRole('heading', { name: heading })).toBeTruthy();
    expect(stands.getByText(line)).toBeTruthy();
  });

  it('does not say the state’s own word again under its heading', async () => {
    const jobs = [
      applyJob({
        id: 'a',
        stop: 'not_applying',
        title: 'Tester',
        company: 'Acme',
        line: 'Not applying',
      }),
    ];
    await at(/Tester at Acme/, { apply: { jobs } });
    const stands = pane().getByRole('region', { name: 'Where it stands' });
    expect(within(stands).queryByText('Not applying')).toBeNull();
  });

  it.each([/Design Engineer at Pinecrest/, /API Engineer at Sable/, /Staff Engineer at Granite/])(
    'that is over at %s offers no way to drop it again',
    async (name) => {
      await at(name);
      expect(pane().queryByRole('button', { name: 'Not applying' })).toBeNull();
    },
  );

  it('opened from Home to be reviewed keeps the focus inside once it is read', async () => {
    const app = await renderApp({ modules: ['apply'] });
    const release = app.engine.hold('module_query');
    await app.user.click(waitingList().getByRole('button', { name: /^Review: / }));
    await screen.findByRole('dialog');
    await settle();
    release();
    await pane().findByRole('button', { name: 'Send application' });
    await waitFor(() => expect(dialog().contains(document.activeElement)).toBe(true));
    expect(document.activeElement).not.toBe(button('Send application'));
  });

  it('gives way to the next once dealt with from Home', async () => {
    const app = await renderApp({ modules: ['apply'] });
    await app.user.click(waitingList().getByRole('button', { name: /^Review: / }));
    await screen.findByRole('dialog', { name: 'UI Engineer' });
    await pane().findByRole('button', { name: 'Send application' });
    await app.user.click(button('Send application'));
    await waitFor(() => expect(dialog().textContent).not.toContain('UI Engineer'));
  });

  it('that has gone says so', async () => {
    const app = await at(/UI Engineer at Harbor Co/);
    app.engine.apply.jobs.splice(
      app.engine.apply.jobs.findIndex((j) => j.row.id === 'review'),
      1,
    );
    app.engine.changed();
    await pane().findByText('That job is no longer here.');
  });
});

describe('what AI cost, on a job’s page', () => {
  async function page(costs: ApplyCost[], usd: number | null = 0.84) {
    const app = await inApply({
      apply: { jobs: [applyJob({ id: 'a', title: 'Spender', usd }, { costs })] },
    });
    await open(app, /Spender at Northwind/);
    await app.user.click(button('Open full page'));
    await screen.findByRole('tab', { name: 'Job' });
    return app;
  }
  const spoken = (e: Element) => e.textContent?.replace(/\s+/g, ' ').trim();

  it('says what it went on, and how much of each on later attempts', async () => {
    await page([
      { on: 'reading', usd: 0.004, again: 0 },
      { on: 'resume', usd: 0.3, again: 0 },
      { on: 'filling', usd: 0.5, again: 0.2 },
      { on: 'unsplit', usd: 0.016, again: 0 },
    ]);
    const list = await screen.findByRole('list', { name: 'AI cost by what it was for' });
    expect(within(list).getAllByRole('listitem').map(spoken)).toEqual([
      'Reading the posting Under $0.01',
      'Resume $0.30',
      'Filling the form $0.50 of which $0.20 on later attempts',
      'Not split $0.02',
    ]);
    expect(spoken(list.closest('dd')!)).toContain('$0.84');
  });

  it('says so where all of one went on later attempts', async () => {
    await page([{ on: 'filling', usd: 0.5, again: 0.5 }]);
    const list = await screen.findByRole('list', { name: 'AI cost by what it was for' });
    expect(spoken(within(list).getByRole('listitem'))).toBe(
      'Filling the form $0.50 all on later attempts',
    );
  });

  it('says nothing where there are no costs', async () => {
    await page([], null);
    expect(screen.queryByRole('list', { name: 'AI cost by what it was for' })).toBeNull();
    expect(screen.getByRole('complementary', { name: 'Facts' }).textContent).not.toContain(
      'AI cost',
    );
  });
});

describe('the settings', () => {
  type Part = 'Profile' | 'Limits' | 'Resumes' | 'Sign-ins';
  /** On Auto Apply's page, or on the subpage named. */
  async function settings(options: FakeOptions = {}, width = 1440, part?: Part) {
    const app = await inApply(options, width);
    await app.user.keyboard('{Meta>},{/Meta}');
    const box = await screen.findByRole('dialog', { name: 'Settings' });
    await app.user.click(within(box).getByRole('button', { name: /^Auto Apply/ }));
    const row = await within(box).findByRole('button', { name: /^Limits, / });
    if (part) {
      const to =
        part === 'Limits'
          ? row
          : within(box).getByRole('button', { name: new RegExp(`^${part}, `) });
      await app.user.click(to);
    }
    return { ...app, box: within(box) };
  }

  const unfold = async (app: Awaited<ReturnType<typeof settings>>, group: string) =>
    app.user.click(app.box.getByText(group));
  const shut = (element: HTMLElement) => element.closest('details')!.open === false;

  it('folds each group of facts, and filters many', async () => {
    const app = await settings({ apply: { profile: { facts: manyFacts() } } }, 1440, 'Profile');
    expect(shut(app.box.getByText('Invented value 2'))).toBe(true);
    await unfold(app, 'Work, 8 facts');
    expect(shut(app.box.getByText('Invented value 2'))).toBe(false);
    await app.user.type(app.box.getByRole('searchbox', { name: 'Filter facts' }), 'value 87');
    expect(shut(app.box.getByText('Invented value 87'))).toBe(false);
    expect(app.box.queryByText('Invented value 2')).toBeNull();
    await app.user.type(app.box.getByRole('searchbox', { name: 'Filter facts' }), 'zz');
    expect(app.box.getByText('No fact matches.')).toBeTruthy();
  });

  const codes = (app: Awaited<ReturnType<typeof settings>>) =>
    app.box.getByRole('switch', { name: 'Get sign-up codes from Mail' }) as HTMLButtonElement;

  it('has a switch for codes from Mail, off until it is turned on', async () => {
    const app = await settings();
    await waitFor(() => expect(codes(app).disabled).toBe(false));
    expect(codes(app).getAttribute('aria-checked')).toBe('false');
    expect(
      app.box.getByText(
        'While signing up, Claude sees your newest mails and opens the one it needs.',
      ),
    ).toBeTruthy();
    await app.user.click(codes(app));
    await waitFor(() => expect(codes(app).getAttribute('aria-checked')).toBe('true'));
    expect(
      app.engine.calls.filter((c) => c.method === 'module_setting_set').at(-1)?.params,
    ).toEqual({
      id: 'apply',
      key: 'mail_codes',
      value: true,
    });
  });

  it('cannot be turned on while Mail could give nothing, and says why', async () => {
    const app = await settings({ noCodes: 'Mail is turned off.' });
    await waitFor(() => expect(app.box.getByText(/Mail is turned off\./)).toBeTruthy());
    expect(codes(app).disabled).toBe(true);
  });

  it('lets Tab pass the groups that are folded', async () => {
    const app = await settings({}, 1440, 'Profile');
    const seen = new Set<Element>();
    for (let i = 0; i < 80; i++) {
      await app.user.tab();
      const at = document.activeElement as Element;
      const folded = at.closest('details:not([open])');
      expect(folded && at !== folded.querySelector('summary'), at.textContent ?? '').toBeFalsy();
      seen.add(at);
    }
    expect([...seen].filter((x) => x.matches('summary')).length).toBeGreaterThan(1);
    expect(seen.has(app.box.getByText('About you, 2 facts').closest('summary') as Element)).toBe(
      true,
    );
  });

  it('has no filter for a few facts', async () => {
    const app = await settings({}, 1440, 'Profile');
    expect(app.box.queryByRole('searchbox', { name: 'Filter facts' })).toBeNull();
    expect(app.box.getByText('About you, 2 facts')).toBeTruthy();
  });

  it('edits a long value in a box that takes several lines', async () => {
    const app = await settings({}, 1440, 'Profile');
    await unfold(app, 'Work, 2 facts');
    await app.user.click(app.box.getByRole('button', { name: /^Notice period/ }));
    expect(app.box.getByRole('textbox', { name: 'Value' }).tagName).toBe('TEXTAREA');
  });

  it('adds, edits and removes facts, and fills a gap', async () => {
    const app = await settings({}, 1440, 'Profile');
    await app.user.type(app.box.getByRole('textbox', { name: 'Marital status' }), 'Single{Enter}');
    await waitFor(() =>
      expect(named(app.engine, 'fact_save')).toEqual([
        { id: null, name: 'Marital status', value: 'Single', group: 'Other', company: null },
      ]),
    );
    await unfold(app, 'Work, 2 facts');
    await app.user.click(app.box.getByRole('button', { name: /^Notice period/ }));
    const value = app.box.getByRole('textbox', { name: 'Value' });
    await app.user.clear(value);
    await app.user.type(value, '15 days');
    await app.user.click(app.box.getByRole('button', { name: 'Save' }));
    await waitFor(() =>
      expect(named(app.engine, 'fact_save')[1]).toEqual({
        id: 'f3',
        name: 'Notice period',
        value: '15 days',
        group: 'Work',
        company: null,
      }),
    );
    await settle();
    await unfold(app, 'About you, 2 facts');
    await app.user.click(await app.box.findByRole('button', { name: /^Email/ }));
    await app.user.click(app.box.getByRole('button', { name: 'Remove' }));
    await waitFor(() => expect(named(app.engine, 'fact_remove')).toEqual([{ id: 'f2' }]));
  });

  it('settles a conflict by choosing', async () => {
    const app = await settings({}, 1440, 'Profile');
    await app.user.click(app.box.getByRole('button', { name: '1.5 years' }));
    await waitFor(() =>
      expect(named(app.engine, 'fact_save')).toEqual([
        { id: null, name: 'Experience', value: '1.5 years', group: 'Other', company: null },
      ]),
    );
  });

  it('shows the value in use, and never saves its mark', async () => {
    const app = await settings(
      {
        apply: { profile: { conflicts: [{ name: 'Experience', values: ['1', '1.5 (used)'] }] } },
      },
      1440,
      'Profile',
    );
    const used = app.box.getByRole('button', { name: '1.5' });
    expect(used.getAttribute('aria-pressed')).toBe('true');
    expect(app.box.getByRole('button', { name: '1' }).getAttribute('aria-pressed')).toBe('false');
    await app.user.click(used);
    await waitFor(() =>
      expect(named(app.engine, 'fact_save')).toEqual([
        { id: null, name: 'Experience', value: '1.5', group: 'Other', company: null },
      ]),
    );
  });

  const waiting = () => ({ apply: { profile: { waiting: applyWaiting() } } });
  const imported = (app: Awaited<ReturnType<typeof settings>>) =>
    within(app.box.getByRole('region', { name: 'Imported profile' }));

  it('shows what a waiting import holds, above the profile', async () => {
    const app = await settings(waiting());
    const box = imported(app);
    expect(
      box.getByText('90 facts, 3 sign-ins, 2 gaps, 1 conflict. New accounts can be made.'),
    ).toBeTruthy();
    expect(box.getByText('Up to 3 years, India, remote, graduated 2025.')).toBeTruthy();
    expect(box.getByText('Experience: 1 or 1.5')).toBeTruthy();
    expect(shut(box.getByText('Invented value 2'))).toBe(true);
    await app.user.click(box.getByText('Work, 8 facts'));
    expect(shut(box.getByText('Invented value 2'))).toBe(false);
    const profile = app.box.getByRole('button', { name: /^Profile, / });
    const region = app.box.getByRole('region', { name: 'Imported profile' });
    expect(region.compareDocumentPosition(profile)).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
  });

  it('accepts a waiting import, after saying it replaces the profile', async () => {
    const app = await settings(waiting());
    expect(imported(app).getByText(/Accepting replaces your profile/)).toBeTruthy();
    await app.user.click(imported(app).getByRole('button', { name: 'Accept' }));
    await app.user.click(
      within(screen.getByRole('dialog', { name: /Use the imported/ })).getByRole('button', {
        name: 'Accept',
      }),
    );
    await waitFor(() => expect(named(app.engine, 'import_accept')).toHaveLength(1));
    await waitFor(() =>
      expect(app.box.queryByRole('region', { name: 'Imported profile' })).toBeNull(),
    );
  });

  it('discards a waiting import', async () => {
    const app = await settings(waiting());
    await app.user.click(imported(app).getByRole('button', { name: 'Discard' }));
    await waitFor(() => expect(named(app.engine, 'import_drop')).toHaveLength(1));
    await waitFor(() =>
      expect(app.box.queryByRole('region', { name: 'Imported profile' })).toBeNull(),
    );
  });

  it('saves limits as they are left', async () => {
    const app = await settings({}, 1440, 'Limits');
    const years = app.box.getByRole('textbox', { name: 'Most years of experience' });
    await app.user.clear(years);
    await app.user.type(years, '5');
    await app.user.tab();
    await waitFor(() =>
      expect(named(app.engine, 'limits_save')).toEqual([
        { maxYears: 5, places: ['India'], remote: true, graduationYear: 2025 },
      ]),
    );
  });

  it('keeps the focus inside after a change takes away what had it', async () => {
    const app = await settings({}, 1440, 'Profile');
    const inside = () =>
      screen.getByRole('dialog', { name: 'Settings' }).contains(document.activeElement);
    await app.user.type(app.box.getByRole('textbox', { name: 'Marital status' }), 'Single{Enter}');
    await waitFor(() =>
      expect(app.box.queryByRole('textbox', { name: 'Marital status' })).toBeNull(),
    );
    await waitFor(() => expect(inside()).toBe(true));
    await app.user.click(app.box.getByRole('button', { name: 'Add a fact' }));
    await app.user.click(app.box.getByRole('button', { name: 'Cancel' }));
    await waitFor(() =>
      expect(document.activeElement).toBe(app.box.getByRole('button', { name: 'Add a fact' })),
    );
  });

  it('says why a resume was refused beside the resumes, and moves to its name', async () => {
    const app = await settings({}, 1440, 'Resumes');
    const file = new File(['just words'], 'Notes.pdf', { type: 'application/pdf' });
    fireEvent.change(app.box.getByLabelText('Resume file'), { target: { files: [file] } });
    const name = await app.box.findByRole('textbox', { name: 'Name' });
    await waitFor(() => expect(document.activeElement).toBe(name));
    await app.user.click(app.box.getByRole('button', { name: 'Add resume' }));
    const why = await app.box.findByRole('alert');
    expect(why.textContent).toContain('That file is not a PDF.');
    expect(why.closest('[data-set]')).toBe(name.closest('[data-set]'));
  });

  it('says why an import was refused beside its button', async () => {
    const app = await settings({}, 1440, 'Profile');
    const file = new File(['nonsense'], 'broken.json', { type: 'application/json' });
    fireEvent.change(app.box.getByLabelText('Profile file'), { target: { files: [file] } });
    const why = await app.box.findByRole('alert');
    const button = app.box.getByRole('button', { name: 'Import a profile' });
    expect(button.parentElement!.nextElementSibling).toBe(why);
  });

  it.each([
    ['Year you graduated', '12', 'Enter a year, such as 2025.'],
    ['Year you graduated', '99999999999999', 'Enter a year, such as 2025.'],
    ['Most years of experience', 'three', 'Enter a number of years, such as 3.'],
    ['Most years of experience', '500', 'Enter a number of years, such as 3.'],
  ])('refuses %s of %s where it was typed', async (label, typed, message) => {
    const app = await settings({}, 1440, 'Limits');
    const field = app.box.getByRole('textbox', { name: label });
    await app.user.clear(field);
    await app.user.type(field, typed);
    await app.user.tab();
    expect(app.box.getByRole('alert').textContent).toBe(message);
    expect(field.getAttribute('aria-invalid')).toBe('true');
    expect(named(app.engine, 'limits_save')).toEqual([]);
  });

  it('adds a PDF resume and says what it is for', async () => {
    const app = await settings({ device: PHONE }, 390, 'Resumes');
    const file = new File(['%PDF-1.4'], 'Backend.pdf', { type: 'application/pdf' });
    fireEvent.change(app.box.getByLabelText('Resume file'), { target: { files: [file] } });
    const about = await app.box.findByRole('textbox', { name: 'Which jobs it is for' });
    await app.user.type(about, 'Server work');
    await app.user.click(app.box.getByRole('button', { name: 'Add resume' }));
    await waitFor(() =>
      expect(named(app.engine, 'resume_add')).toEqual([
        { name: 'Backend', about: 'Server work', data: btoa('%PDF-1.4') },
      ]),
    );
  });

  it('sends no resume from a paired device that the link cannot carry', async () => {
    const app = await settings({ device: PHONE }, 390, 'Resumes');
    const file = new File([new Uint8Array(900_000)], 'Big.pdf', { type: 'application/pdf' });
    fireEvent.change(app.box.getByLabelText('Resume file'), { target: { files: [file] } });
    const why = await app.box.findByRole('alert');
    expect(why.textContent).toBe(
      'That file is 900 KB. From this device a resume can be 750 KB at most: add it on the Mac.',
    );
    expect(app.box.queryByRole('textbox', { name: 'Which jobs it is for' })).toBeNull();
    expect(named(app.engine, 'resume_add')).toEqual([]);
  });

  it('makes a resume the usual one', async () => {
    const app = await settings({}, 1440, 'Resumes');
    await app.user.click(app.box.getByRole('button', { name: /^Frontend/ }));
    await app.user.click(app.box.getByRole('switch', { name: 'Usual resume' }));
    await app.user.click(app.box.getByRole('button', { name: 'Save' }));
    await waitFor(() =>
      expect(named(app.engine, 'resume_save')).toEqual([
        { id: 'r2', name: 'Frontend', about: 'Interface work', usual: true },
      ]),
    );
  });

  it('shows sign-ins without a password and removes one', async () => {
    const app = await settings({}, 1440, 'Sign-ins');
    expect(app.box.getByText('jobs.northwind.example')).toBeTruthy();
    expect(app.box.queryByText(/password:/i)).toBeNull();
    await app.user.click(
      app.box.getByRole('button', { name: 'Remove sign-in for jobs.northwind.example' }),
    );
    await app.user.click(
      within(screen.getByRole('dialog', { name: /Remove this sign-in/ })).getByRole('button', {
        name: 'Remove',
      }),
    );
    await waitFor(() => expect(named(app.engine, 'login_remove')).toEqual([{ id: 'l1' }]));
  });

  it('pauses applying', async () => {
    const app = await settings();
    await app.user.click(app.box.getByRole('switch', { name: 'Pause applying' }));
    await waitFor(() => expect(named(app.engine, 'pause')).toHaveLength(1));
  });
});

describe('Home', () => {
  it('shows what waits and how many were applied to this week', async () => {
    await renderApp({
      modules: ['apply'],
      apply: { jobs: [applyJob({ id: 'a', state: 'applied' })] },
    });
    expect(screen.getByRole('complementary', { name: 'Figures' }).textContent).toContain(
      '1 applied this week',
    );
  });
});

describe('What a real posting says', () => {
  it('gives a sentence only where it adds something, and only once', () => {
    const fact = (name: string, value: string, quote: string | null) => ({ name, value, quote });
    const line = 'Pune, India. Reposted 20 hours ago. Over 100 people applied';
    expect(
      quoted([
        fact('office', 'On site', 'On-site'),
        fact('place', 'Pune, India', line),
        fact('applicants', 'Over 100', line),
        fact('experience', '3 years', 'You have 3 years of experience.'),
      ]).map((f) => f.quote),
    ).toEqual([null, line, null, 'You have 3 years of experience.']);
  });

  it('reads its own data as a person would write it', () => {
    expect(notedValue('2026-10-15')).toBe('15 October 2026');
    expect(notedValue('full time')).toBe('Full time');
  });

  it('knows a rule that the line above has quoted', () => {
    expect(repeats('4+ years of experience.', '“4+ years of experience”, your limit is 3')).toBe(
      true,
    );
    expect(repeats('Only for 2026 graduates.', '“4+ years of experience”')).toBe(false);
  });
});

describe('what a tester met on a phone', () => {
  const phone = { device: PHONE };

  it("opens a row's options as a sheet, with the toast inside it", async () => {
    const app = await inApply(phone, 390);
    await app.user.click(screen.getAllByRole('button', { name: /^Options: / })[0]!);
    expect(dialog().classList.contains('menu')).toBe(true);
    expect(dialog().querySelector('.grab')).toBeTruthy();
    expect(dialog().querySelector('.toasts.inline')).toBeTruthy();
  });

  it('never says nothing matches from the answer to another question', async () => {
    const app = await inApply(phone, 390);
    // Ready with nothing in it, then Queued asked for while the Mac is slow to answer.
    await app.user.type(screen.getByRole('searchbox', { name: 'Search jobs' }), 'zzz');
    await screen.findByRole('heading', { name: 'No jobs match' });
    // With a saved copy of that question the phone would show it meanwhile.
    app.engine.forget('module_query');
    const release = app.engine.hold('module_query');
    await app.user.click(screen.getAllByRole('button', { name: 'Clear filters' })[0]!);
    expect(screen.queryByRole('heading', { name: 'No jobs match' })).toBeNull();
    expect(screen.getByText('Reading your jobs')).toBeTruthy();
    release();
    await waitFor(() => expect(titles().length).toBeGreaterThan(5));
  });

  it('keeps what was sent in the form until the answer takes its place', async () => {
    const app = await inApply();
    await open(app, /^2 questions/);
    await app.user.click(pane().getByRole('radio', { name: 'Yes' }));
    const release = app.engine.hold('module_query');
    await app.user.click(button('Send answers'));
    await waitFor(() => expect(named(app.engine, 'answer')).toHaveLength(1));
    expect(pane().getByRole<HTMLInputElement>('textbox', { name: /notice/ }).value).toBe('15 days');
    expect(pane().getByRole('radio', { name: 'Yes' }).getAttribute('aria-checked')).toBe('true');
    release();
    await screen.findByText('Answers sent.');
  });

  it('counts the questions as no item of another list', async () => {
    const app = await inApply();
    await open(app, /^2 questions/);
    expect(dialog().querySelector('.pos')!.textContent).toBe('');
  });

  it('fades a sheet under its header once scrolled', async () => {
    const app = await inApply(phone, 390);
    await app.user.click(screen.getByRole('button', { name: 'Sort and filter' }));
    const body = dialog().querySelector<HTMLElement>('.mbody')!;
    body.scrollTop = 40;
    fireEvent.scroll(body);
    expect(body.classList.contains('under')).toBe(true);
  });

  it('puts the keyboard away on its Search key', async () => {
    const app = await inApply(phone, 390);
    const box = screen.getByRole('searchbox', { name: 'Search jobs' });
    await app.user.type(box, 'quill{Enter}');
    expect(document.activeElement).not.toBe(box);
  });

  it('draws cards where the table has no room', async () => {
    const measure = (name: 'clientWidth' | 'offsetWidth', of: (e: HTMLElement) => number) =>
      vi.spyOn(HTMLElement.prototype, name, 'get').mockImplementation(function (this: HTMLElement) {
        return of(this);
      });
    const room = measure('clientWidth', (e) => (e.className.startsWith('fitruler') ? 560 : 0));
    const need = measure('offsetWidth', (e) =>
      e.parentElement?.className.startsWith('fitruler') ? 744 : 0,
    );
    await inApply({}, 844);
    await waitFor(() => expect(screen.queryByRole('table')).toBeNull());
    expect(screen.getByRole('button', { name: 'Sort and filter' })).toBeTruthy();
    room.mockRestore();
    need.mockRestore();
  });

  it('opens a picture larger, in a sheet', async () => {
    const app = await inApply(phone, 390);
    await open(app, /UI Engineer at Harbor Co/);
    await app.user.click(button('Open full page'));
    await screen.findByRole('tablist');
    await app.user.click(screen.getByRole('tab', { name: 'Attempts' }));
    await app.user.click(
      await screen.findByRole('button', { name: 'Enlarge the picture of page 2, after filling' }),
    );
    const sheet = await screen.findByRole('dialog', { name: 'Page 2, after filling' });
    const box = sheet.querySelector<HTMLElement>('.mbody.zoom')!;
    const picture = box.querySelector('img')!;
    // Fitted to begin with; a double tap zooms in, and another back out.
    expect(picture.style.width).toBe('');
    const tap = (time: number) => {
      for (const [type, touches] of [
        ['touchstart', [{ clientX: 90, clientY: 90 }]],
        ['touchend', []],
      ] as const) {
        const event = new Event(type, { bubbles: true });
        Object.defineProperties(event, { touches: { value: touches }, timeStamp: { value: time } });
        box.dispatchEvent(event);
      }
    };
    tap(1000);
    tap(1100);
    expect(picture.style.width).toBe('250%');
    tap(2000);
    tap(2100);
    expect(picture.style.width).toBe('100%');
  });
});

describe('dragging by the handle', () => {
  /** Rows 120px tall down the page, each handle near its row's foot, as on a phone's card. */
  const laid = () =>
    vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function (
      this: Element,
    ) {
      const at = [...document.querySelectorAll('[data-row]')].indexOf(this);
      const top = at < 0 ? 0 : 200 + at * 120;
      return { top, bottom: top + (at < 0 ? 0 : 120), height: 120 } as DOMRect;
    });
  const handle = (id: string) =>
    200 +
    [...document.querySelectorAll<HTMLElement>('[data-row]')].findIndex(
      (r) => r.dataset.row === id,
    ) *
      120 +
    100;
  function pull(id: string, to: number) {
    const grip = document.querySelector(`[data-row="${id}"] .grip`)!;
    const from = handle(id);
    fireEvent.pointerDown(grip, { clientY: from, pointerId: 1 });
    fireEvent.pointerMove(grip, { clientY: (from + to) / 2, pointerId: 1 });
    fireEvent.pointerMove(grip, { clientY: to, pointerId: 1 });
    fireEvent.pointerUp(grip, { clientY: to, pointerId: 1 });
  }
  const queue = (state: 'queued' | 'ready') => [
    ...(state === 'queued' ? [applyJob({ id: 'run', state: 'running', title: 'Run' })] : []),
    ...['a', 'b', 'c'].map((id) => applyJob({ id, state, title: id.toUpperCase() })),
  ];

  for (const state of ['queued', 'ready'] as const) {
    // The row, the row whose handle the finger is let go on, and what is asked for.
    const cases: [string, string, object][] = [
      ['b', 'a', { first: true }],
      ['c', 'a', { first: true }],
      ['c', 'b', { after: 'a' }],
      ['a', 'b', { after: 'b' }],
      ['a', 'c', { after: 'c' }],
      ['b', 'c', { after: 'c' }],
    ];
    for (const [id, onto, asked] of cases) {
      it(`takes ${id} to where ${onto} is in ${state}`, async () => {
        const app = await inApply({ device: PHONE, apply: { jobs: queue(state) } }, 390);
        const rects = laid();
        pull(id, handle(onto));
        rects.mockRestore();
        await waitFor(() => expect(named(app.engine, 'reorder')).toEqual([place(id, asked)]));
      });
    }
  }

  it('means first when let go on the running job, which cannot be passed', async () => {
    const app = await inApply({ device: PHONE, apply: { jobs: queue('queued') } }, 390);
    const rects = laid();
    pull('c', 210);
    rects.mockRestore();
    await waitFor(() =>
      expect(named(app.engine, 'reorder')).toEqual([place('c', { first: true })]),
    );
  });

  it('asks for nothing when the row is put back where it was', async () => {
    const app = await inApply({ device: PHONE, apply: { jobs: queue('queued') } }, 390);
    const rects = laid();
    pull('b', handle('b') - 30);
    rects.mockRestore();
    await settle();
    expect(named(app.engine, 'reorder')).toEqual([]);
  });
});

describe('a week too wide for the screen', () => {
  it('shows a whole number of days, today among them', () => {
    expect(across(300, 40, 2)).toBeNull();
    expect(across(300, 60, 2)).toEqual({ count: 4, width: 73.5 });
    expect(firstShown(5, 4)).toBe(2);
    expect(firstShown(6, 4)).toBe(3);
    expect(firstShown(0, 4)).toBe(0);
  });
});

describe('a notice that comes and goes on a phone', () => {
  it('leaves what is below it where it was', async () => {
    const app = await inApply({ device: PHONE }, 390);
    const scroller = document.getElementById('scroll')!;
    scroller.scrollTop = 300;
    const rects = vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(() => {
      const top = document.querySelector('#col .banner') ? 164 : 100;
      return { top, bottom: top, height: 0 } as DOMRect;
    });
    app.engine.apply.act('pause', null);
    app.engine.changed();
    await screen.findByText(/Nothing is applied until you resume/);
    await waitFor(() => expect(scroller.scrollTop).toBe(364));
    rects.mockRestore();
  });
});
