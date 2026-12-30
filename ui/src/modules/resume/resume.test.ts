/** Resume's screens, at the level of what the user sees and does. */
/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { fireEvent, screen, waitFor, within } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { type FakeOptions, fakeEngine, PHONE } from '../../test/fake-engine';
import { entry, highlight, page } from '../../test/fake-resume';
import { changes, places, renderApp, settle } from '../../test/render';

type App = Awaited<ReturnType<typeof renderApp>>;

async function inResume(options: FakeOptions = {}, width = 1440) {
  const all = { modules: ['resume' as const], ...options };
  const app = await renderApp(all, width, fakeEngine(all));
  await app.user.click(within(places()).getByRole('button', { name: /^Resume/ }));
  return app;
}
const main = () => screen.getByRole('main');
const region = (name: string) => screen.getByRole('region', { name });
const dialog = () => screen.getByRole('dialog');
const pane = () => within(dialog());
const button = (name: string | RegExp) => pane().getByRole('button', { name });
const field = (name: string | RegExp) => pane().getByRole<HTMLInputElement>('textbox', { name });
const footer = () => [...dialog().querySelectorAll('.mf button')].map((b) => b.textContent?.trim());
const named = (app: App, name: string) =>
  changes(app.engine)
    .map((c) => c.params as unknown as { name: string; input: unknown })
    .filter((p) => p.name === name)
    .map((p) => p.input);

async function open(app: App, name: RegExp | string) {
  await app.user.click(within(main()).getByRole('button', { name }));
  await screen.findByRole('dialog');
  await waitFor(() => expect(pane().queryAllByText('Reading')).toHaveLength(0));
}
const openEntry = (app: App) => open(app, /^Maplewood/);
const openPage = async (app: App) => {
  await open(app, /^Software Engineer/);
  await pane().findByRole('img', { name: /one page/ });
};
const openTelling = async (app: App) => {
  await open(app, /^Tell it about your work/);
  await pane().findByRole('log');
};

describe('the list', () => {
  it('starts with telling, then what is worth adding, the work and the resumes', async () => {
    await inResume();
    const headings = screen.getAllByRole('heading', { level: 2 }).map((h) => h.textContent);
    expect(headings).toEqual(['Worth adding', 'Your work', 'Resumes', 'Tailored']);
    const work = within(region('Your work')).getByRole('button', { name: /^Maplewood/ });
    expect(work.textContent).toContain('Backend Engineer · Aug 2025 to now');
    expect(work.textContent).toContain('2 highlights');
    expect(work.textContent).toContain('1 to answer');
    expect(within(region('Resumes')).getByText('Not made')).toBeTruthy();
    expect(within(region('Tailored')).getByText('Platform Engineer at Fernhill')).toBeTruthy();
  });

  it('says what to do the first time, and starts telling', async () => {
    const app = await inResume({ resume: { fresh: true } });
    expect(screen.getByRole('heading', { name: 'Start with what you have done' })).toBeTruthy();
    await app.user.click(within(main()).getByRole('button', { name: 'Tell it about your work' }));
    expect(await screen.findByRole('dialog', { name: 'Tell it about your work' })).toBeTruthy();
  });

  it('asks a gap’s question when it is pressed, and can dismiss it', async () => {
    const app = await inResume();
    await open(app, /^Automated tests/);
    expect(pane().getByText(/Have you written tests/)).toBeTruthy();
    await app.user.click(button('Close'));
    await settle();
    await app.user.click(within(main()).getByRole('button', { name: 'Dismiss Automated tests' }));
    await waitFor(() => expect(named(app, 'gap_dismiss')).toEqual([{ id: 'g1' }]));
    await waitFor(() => expect(screen.queryByRole('region', { name: 'Worth adding' })).toBeNull());
  });

  it('says when something keeps a page from being made', async () => {
    await inResume({ resume: { missing: 'Add your name first.' } });
    expect(screen.getByText('Add your name first.')).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Open settings' })).toBeTruthy();
  });
});

describe('telling', () => {
  it('shows what was told and what was understood', async () => {
    const app = await inResume();
    await openTelling(app);
    expect(pane().getByRole('log').textContent).toContain('typed in by hand every morning');
    expect(pane().getByRole('log').textContent).toContain('Added 1 highlight to Maplewood.');
    const card = within(pane().getByRole('article', { name: 'Invoice import' }));
    expect(card.getByText('New')).toBeTruthy();
    expect(card.getByRole('button', { name: 'Edit Result: Not said yet' })).toBeTruthy();
    expect(card.getByText('How many invoices came in on a usual day?')).toBeTruthy();
    expect(card.getByText(/200 invoices a day/)).toBeTruthy();
    expect(card.getByText(/Reads as/)).toBeTruthy();
  });

  it('sends what is said, and takes more at once', async () => {
    const app = await inResume();
    await openTelling(app);
    const box = field('Tell it about your work');
    await app.user.type(box, 'I wrote the nightly reports');
    await app.user.keyboard('{Meta>}{Enter}{/Meta}');
    await waitFor(() =>
      expect(named(app, 'tell')).toEqual([
        {
          text: 'I wrote the nightly reports',
          entry: null,
          highlight: null,
          gap: null,
          repo: null,
          file: null,
        },
      ]),
    );
    await waitFor(() => expect(box.value).toBe(''));
    expect(pane().getByText('Working out your highlights')).toBeTruthy();
    app.engine.resume.answer();
    app.engine.changed();
    expect(await pane().findByRole('article', { name: 'Nightly reports' })).toBeTruthy();
  });

  it('says why nothing was sent', async () => {
    const app = await inResume();
    await openTelling(app);
    await app.user.click(button('Tell it'));
    expect((await pane().findByRole('alert')).textContent).toContain('Say something');
    expect(named(app, 'tell')).toEqual([]);
  });

  it('keeps unsent words when closed', async () => {
    const app = await inResume();
    await openTelling(app);
    await app.user.type(field('Tell it about your work'), 'half a thought');
    await app.user.click(button('Close'));
    await settle();
    await openTelling(app);
    expect(field('Tell it about your work').value).toBe('half a thought');
  });

  it('takes a folder on the Mac and a file', async () => {
    const app = await inResume();
    await openTelling(app);
    await app.user.click(button('Add a folder'));
    await app.user.type(field('Folder on your Mac'), '~/Code/orchard');
    await app.user.upload(
      pane().getByLabelText('File to read'),
      new File(['notes'], 'notes.md', { type: 'text/markdown' }),
    );
    await pane().findByText('notes.md');
    await app.user.click(button('Tell it'));
    await waitFor(() =>
      expect(named(app, 'tell')).toMatchObject([
        { text: '', repo: '~/Code/orchard', file: { name: 'notes.md', data: btoa('notes') } },
      ]),
    );
  });

  it('takes a telling back', async () => {
    const app = await inResume();
    await openTelling(app);
    await app.user.click(button(/^Undo: Added 1 highlight/));
    await waitFor(() => expect(named(app, 'telling_undo')).toEqual([{ id: 't1' }]));
    expect(await within(pane().getByRole('log')).findByText(/Taken back/)).toBeTruthy();
  });

  it('answers a highlight’s question where it is asked, or skips it', async () => {
    const app = await inResume();
    await openTelling(app);
    const card = () => within(pane().getByRole('article', { name: 'Invoice import' }));
    await app.user.type(card().getByRole('textbox'), 'About 200{Enter}');
    await waitFor(() =>
      expect(named(app, 'tell')).toMatchObject([
        { text: 'About 200', entry: 'e1', highlight: 'h1' },
      ]),
    );
    await app.user.click(card().getByRole('button', { name: 'Skip this question' }));
    await waitFor(() => expect(named(app, 'question_skip')).toEqual([{ id: 'h1' }]));
    await waitFor(() => expect(card().queryByText(/usual day/)).toBeNull());
  });

  it('uses an estimate only when accepted, as suggested or changed', async () => {
    const app = await inResume();
    await openTelling(app);
    const card = () => within(pane().getByRole('article', { name: 'Invoice import' }));
    await app.user.click(card().getByRole('button', { name: 'Change' }));
    const input = card().getByRole('textbox', { name: 'Your estimate' });
    await app.user.clear(input);
    await app.user.type(input, 'about 8 hours a day{Enter}');
    await waitFor(() =>
      expect(named(app, 'estimate_accept')).toEqual([{ id: 'h1', text: 'about 8 hours a day' }]),
    );
    expect(await card().findByText(/Estimate you accepted: about 8 hours a day/)).toBeTruthy();
  });

  it('edits any part of a highlight in place', async () => {
    const app = await inResume();
    await openTelling(app);
    const card = within(pane().getByRole('article', { name: 'Invoice import' }));
    await app.user.click(card.getByRole('button', { name: 'Edit Result: Not said yet' }));
    const result = field('Result');
    expect(document.activeElement).toBe(result);
    await app.user.type(result, 'No more typing');
    await app.user.keyboard('{Meta>}{Enter}{/Meta}');
    await waitFor(() =>
      expect(named(app, 'highlight_save')).toMatchObject([
        { id: 'h1', entry: 'e1', result: 'No more typing', with: ['Rust', 'PostgreSQL'] },
      ]),
    );
    expect(named(app, 'tell')).toEqual([]);
    await waitFor(() => expect(document.activeElement).toBe(button('Edit Result: No more typing')));
  });

  it('marks what was new as seen once it is left', async () => {
    const app = await inResume();
    await openTelling(app);
    expect(named(app, 'highlight_seen')).toEqual([]);
    await app.user.click(button('Close'));
    await waitFor(() => expect(named(app, 'highlight_seen')).toEqual([{ ids: ['h1'] }]));
  });

  it('draws the general resume of a kind beside it, or offers to make it', async () => {
    const app = await inResume();
    await openTelling(app);
    await app.user.click(pane().getByRole('radio', { name: 'Page' }));
    expect(await pane().findByRole('img', { name: /Software Engineer, one page/ })).toBeTruthy();
    await app.user.click(pane().getByRole('radio', { name: 'Data Engineer' }));
    await app.user.click(await pane().findByRole('button', { name: 'Make it' }));
    await waitFor(() => expect(named(app, 'make')).toEqual([{ id: 'k2' }]));
  });

  it('has three tabs on a phone, and nothing typed is lost between them', async () => {
    const app = await inResume({ device: PHONE }, 390);
    await openTelling(app);
    await app.user.type(field('Tell it about your work'), 'still here');
    expect(pane().queryByRole('article')).toBeNull();
    await app.user.click(pane().getByRole('radio', { name: 'Highlights' }));
    expect(pane().getByRole('article', { name: 'Invoice import' })).toBeTruthy();
    expect(footer()).toEqual(['Done']);
    await app.user.click(pane().getByRole('radio', { name: 'Tell' }));
    expect(field('Tell it about your work').value).toBe('still here');
    expect(footer()).toEqual(['Tell it']);
  });
});

describe('an entry', () => {
  it('shows its details and its highlights, and leads to telling about it', async () => {
    const app = await inResume();
    await openEntry(app);
    expect(pane().getByRole('heading', { name: 'Maplewood' })).toBeTruthy();
    expect(pane().getAllByRole('article')).toHaveLength(2);
    await app.user.click(button('Tell more'));
    await pane().findByRole('log');
    expect(pane().getByText('About Maplewood')).toBeTruthy();
    await app.user.type(field('Tell it about your work'), 'more');
    await app.user.click(button('Tell it'));
    await waitFor(() => expect(named(app, 'tell')).toMatchObject([{ entry: 'e1' }]));
  });

  it('changes its details, asking for a year when only a month is given', async () => {
    const app = await inResume();
    await openEntry(app);
    await app.user.click(button('Edit details'));
    await app.user.clear(field('From year'));
    await app.user.click(button('Save details'));
    expect(pane().getByRole('alert').textContent).toContain('a year of four digits');
    await app.user.type(field('From year'), '2024');
    await app.user.click(button('Save details'));
    await waitFor(() =>
      expect(named(app, 'entry_save')).toMatchObject([
        { id: 'e1', name: 'Maplewood', start: '2024-08', end: null, current: true },
      ]),
    );
  });

  it('keeps or drops what a repository suggested, and shows what is out of date', async () => {
    const app = await inResume();
    await open(app, /^Orchard/);
    expect(pane().getByText('~/Code/orchard')).toBeTruthy();
    expect(pane().getByText(/The repository now says/).textContent).toContain('by a link');
    await app.user.click(button('Keep all'));
    await waitFor(() => expect(named(app, 'suggestion_keep')).toEqual([{ ids: ['h4'] }]));
    await app.user.click(button('Leave Sign-in as it is'));
    await waitFor(() => expect(named(app, 'suggestion_drop')).toEqual([{ ids: ['h5'] }]));
    await app.user.click(button('Update from repository'));
    expect(await pane().findByText('Reading the repository')).toBeTruthy();
  });

  it('takes a highlight by hand', async () => {
    const app = await inResume();
    await openEntry(app);
    await app.user.click(button('Add a highlight by hand'));
    await app.user.type(field('You did'), 'Mentored two interns');
    await app.user.click(button('Save'));
    await waitFor(() =>
      expect(named(app, 'highlight_save')).toMatchObject([
        { id: null, entry: 'e1', did: 'Mentored two interns' },
      ]),
    );
    expect(await pane().findAllByRole('article')).toHaveLength(3);
  });

  it('is removed with Undo', async () => {
    const app = await inResume();
    await openEntry(app);
    await app.user.click(button('Remove entry'));
    await waitFor(() => expect(named(app, 'entry_remove')).toEqual([{ id: 'e1' }]));
    // The next one takes its place, and Undo brings it back.
    expect(await pane().findByRole('heading', { name: 'Orchard' })).toBeTruthy();
    await settle();
    await app.user.click(await pane().findByRole('button', { name: 'Undo' }));
    expect(await pane().findByRole('heading', { name: 'Maplewood' })).toBeTruthy();
  });

  it('can be written by hand from nothing', async () => {
    const app = await inResume();
    await app.user.click(within(main()).getByRole('button', { name: 'Add an entry by hand' }));
    await screen.findByRole('dialog', { name: 'Add an entry' });
    await app.user.click(button('Add entry'));
    expect(pane().getByRole('alert').textContent).toContain('Say what it is called.');
    await app.user.type(field('Company'), 'Lumen Labs');
    await app.user.click(button('Add entry'));
    await waitFor(() =>
      expect(named(app, 'entry_save')).toMatchObject([
        { id: null, kind: 'job', name: 'Lumen Labs', start: null },
      ]),
    );
  });
});

describe('a page', () => {
  afterEach(() => {
    delete window.TalariaAndroid;
  });

  it('is a picture with a named button over each line, in reading order', async () => {
    const app = await inResume();
    await openPage(app);
    const picture = pane().getByRole<HTMLImageElement>('img');
    expect(picture.src).toMatch(/^data:image\/svg\+xml/);
    const lines = pane().getAllByRole('button', { name: /^Edit line:/ });
    expect(lines.map((l) => l.getAttribute('aria-label'))[1]).toBe(
      'Edit line: Built an invoice importer in Rust that replaced daily hand entry',
    );
    expect(lines).toHaveLength(5);
  });

  it('edits a line where it stands and gives the focus back', async () => {
    const app = await inResume();
    await openPage(app);
    await app.user.click(button(/^Edit line: Cut order search/));
    const box = field('Line under Maplewood');
    expect(document.activeElement).toBe(box);
    await app.user.clear(box);
    await app.user.type(box, 'Made search instant{Enter}');
    await waitFor(() =>
      expect(named(app, 'line_save')).toEqual([
        { id: 'p1', line: 'l2', text: 'Made search instant' },
      ]),
    );
    await waitFor(() =>
      expect(document.activeElement).toBe(button('Edit line: Made search instant')),
    );
  });

  it('closes a line with Escape and keeps the page open', async () => {
    const app = await inResume();
    await openPage(app);
    await app.user.click(button(/^Edit line: Cut order search/));
    await app.user.keyboard('{Escape}');
    expect(pane().queryByRole('form', { name: 'Edit line' })).toBeNull();
    expect(screen.getByRole('dialog')).toBeTruthy();
  });

  it('takes a line out, or uses one that did not fit', async () => {
    const app = await inResume();
    await openPage(app);
    await app.user.click(button(/^Edit line: Cut order search/));
    await app.user.click(button('Use another'));
    const spare = within(pane().getByRole('list', { name: 'Lines that did not fit' }));
    expect(spare.getAllByRole('button')[0]!.textContent).toContain('Matched supplier files');
    await app.user.click(spare.getAllByRole('button')[0]!);
    await waitFor(() =>
      expect(named(app, 'line_use')).toEqual([{ id: 'p1', line: 's1', instead: 'l2' }]),
    );
    await settle();
    await app.user.click(button(/^Edit line: Built plot booking/));
    await app.user.click(button('Take out'));
    await waitFor(() => expect(named(app, 'line_remove')).toEqual([{ id: 'p1', line: 'l3' }]));
  });

  it('shows a change as old against new, to keep or drop', async () => {
    const app = await inResume();
    await openPage(app);
    await app.user.type(field('Say what to change'), 'Lead with payments');
    await app.user.click(button('Change'));
    const change = within(await pane().findByRole('region', { name: 'Change to decide on' }));
    expect(change.getByText('Lead with payments')).toBeTruthy();
    expect(change.getByText(/payments and import pipelines/)).toBeTruthy();
    expect(pane().queryAllByRole('button', { name: /^Edit line:/ })).toHaveLength(0);
    await app.user.click(change.getByRole('button', { name: 'Keep' }));
    await waitFor(() => expect(named(app, 'change_keep')).toEqual([{ id: 'p1' }]));
  });

  it('says in one line what a change left out', async () => {
    const app = await inResume();
    await openPage(app);
    await app.user.type(field('Say what to change'), 'Add Kubernetes');
    await app.user.click(button('Change'));
    const change = within(await pane().findByRole('region', { name: 'Change to decide on' }));
    expect(change.getByText(/Nothing in your work shows Kubernetes/)).toBeTruthy();
    expect(change.getByRole('button', { name: 'Keep' })).toBeTruthy();
  });

  it('says what was wanted and how it is met, and strikes a stretched skill', async () => {
    const app = await inResume();
    await openPage(app);
    const wants = within(pane().getByRole('region', { name: 'What they want' }));
    const items = wants.getAllByRole('listitem').map((li) => li.textContent?.replace(/\s+/g, ' '));
    expect(items[0]).toContain('Shown');
    expect(items[1]).toContain('Close skill');
    expect(items[2]).toContain('Gap');
    expect(pane().getByText(/work with others/)).toBeTruthy();
    await app.user.click(button('Strike Java'));
    await waitFor(() =>
      expect(named(app, 'skill_strike')).toEqual([{ name: 'Java', struck: true }]),
    );
    expect(await pane().findByRole('button', { name: 'Allow Java' })).toBeTruthy();
  });

  it('says when the work changed since, and makes it again', async () => {
    const app = await inResume({ resume: { general: { stale: true } } });
    await openPage(app);
    expect(pane().getByText(/Your work changed since/)).toBeTruthy();
    await app.user.click(button('Make again'));
    await waitFor(() => expect(named(app, 'make_again')).toEqual([{ id: 'p1' }]));
    expect(await pane().findByText('Making your resume')).toBeTruthy();
    app.engine.resume.step('Fitting one page');
    app.engine.changed();
    expect(await pane().findByText('Fitting one page')).toBeTruthy();
  });

  it('keeps the same rows from step to step while it is made', async () => {
    const app = await inResume();
    await openPage(app);
    await app.user.click(button('Make again'));
    await pane().findByText('Making your resume');
    const rows = () =>
      within(pane().getByRole('status', { name: 'Progress' })).getAllByRole('listitem');
    const count = rows().length;
    expect(count).toBe(4);
    let furthest = 0;
    for (const step of [
      'Thinking about the role',
      'Deciding what to argue',
      'Writing',
      'Someone new to it is reading it',
      'Rewriting it',
      'Checking the changed lines',
    ]) {
      app.engine.resume.step(step);
      app.engine.changed();
      await waitFor(() => expect(rows().some((r) => r.textContent?.includes(step))).toBe(true));
      expect(rows()).toHaveLength(count);
      // It never goes back, and the reading and what follows it stand in the last row.
      const now = () => rows().findIndex((r) => r.classList.contains('now'));
      await waitFor(() => expect(rows()[now()]?.textContent).toContain(step));
      const at = now();
      expect(at).toBeGreaterThanOrEqual(furthest);
      furthest = at;
      expect(at === 3).toBe(/reading it|Rewriting|Checking/.test(step));
    }
  });

  it('says why it could not be made, and tries again', async () => {
    const app = await inResume({
      resume: { general: { state: 'failed', note: 'The AI did not answer.', sections: [] } },
    });
    await open(app, /^Software Engineer/);
    expect((await pane().findByRole('alert')).textContent).toContain('The AI did not answer.');
    await app.user.click(button('Try again'));
    await waitFor(() => expect(named(app, 'make_again')).toEqual([{ id: 'p1' }]));
  });

  it('opens the form with the posting in it when a tailored one could not be made', async () => {
    const note = 'The posting says too little to tailor to.';
    const failed = page({ id: 'p7', name: '', state: 'failed', note, posting: 'We are hiring.' });
    const app = await inResume({ resume: { tailored: [failed] } });
    await open(app, /^Tailored resume/);
    await app.user.click(await pane().findByRole('button', { name: 'Change the posting' }));
    const form = await screen.findByRole('dialog', { name: 'Tailor for a job' });
    const typed = within(form).getByRole('textbox', { name: 'The posting' });
    expect((typed as HTMLTextAreaElement).value).toBe('We are hiring.');
  });

  it('saves the PDF as a download in a browser', async () => {
    const click = vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(() => {});
    URL.createObjectURL = () => 'blob:saved';
    URL.revokeObjectURL = () => {};
    const app = await inResume();
    await openPage(app);
    await app.user.click(button('Save PDF'));
    await waitFor(() => expect(click).toHaveBeenCalled());
    expect(await screen.findByText(/Saved to your downloads as Sam Carter/)).toBeTruthy();
    click.mockRestore();
  });

  it('saves the PDF through Android’s own writing', async () => {
    const written: string[] = [];
    window.TalariaAndroid = {
      saveStart: () => '1',
      saveState: () => 'ready',
      saveChunk: (_, data) => !!written.push(data),
      saveEnd: () => 'Saved to Documents/Talaria.',
    };
    const app = await inResume({ device: PHONE }, 390);
    await openPage(app);
    await app.user.click(button('Save PDF'));
    expect(await screen.findByText('Saved to Documents/Talaria.')).toBeTruthy();
    expect(written.join('')).toBe(btoa('%PDF-1.4 invented'));
  });
});

describe('a resume not yet made', () => {
  it('makes it and opens the page as it is made', async () => {
    const app = await inResume();
    await open(app, /^Data Engineer/);
    await app.user.click(button('Make it'));
    expect(await pane().findByText('Making your resume')).toBeTruthy();
    app.engine.resume.finish();
    app.engine.changed();
    expect(await pane().findByRole('img', { name: /Data Engineer/ })).toBeTruthy();
  });
});

describe('tailoring', () => {
  it('asks for the posting, then shows the page being made', async () => {
    const app = await inResume();
    await app.user.click(within(main()).getByRole('button', { name: 'Tailor for a job' }));
    await screen.findByRole('dialog', { name: 'Tailor for a job' });
    await app.user.click(button('Tailor my resume'));
    expect(pane().getByRole('alert').textContent).toContain('Paste the job posting');
    await app.user.type(field('Company (optional)'), 'Harbor Co');
    await app.user.type(field('The posting'), 'We need someone who writes Rust.');
    await app.user.click(button('Tailor my resume'));
    expect(await pane().findByText('Making your resume')).toBeTruthy();
    expect(named(app, 'tailor')).toEqual([
      { company: 'Harbor Co', title: '', posting: 'We need someone who writes Rust.' },
    ]);
  });
});

describe('settings', () => {
  async function inSettings(app: App) {
    fireEvent.keyDown(window, { key: ',', metaKey: true });
    await screen.findByRole('dialog', { name: 'Settings' });
    await app.user.click(within(dialog()).getByRole('button', { name: /^Resume/ }));
    await within(dialog()).findByRole('button', { name: /^About you/ });
  }
  const to = async (app: App, name: RegExp) => {
    await app.user.click(button(name));
    await within(dialog()).findByRole('heading', { level: 2, name });
  };

  it('has a row for each part, saying what is in it', async () => {
    const app = await inResume();
    await inSettings(app);
    expect(button('About you, Sam Carter, Software Engineer')).toBeTruthy();
    expect(button('Kinds of role, Software Engineer, Data Engineer')).toBeTruthy();
    expect(button('Skills, 3 skills, 1 close skill')).toBeTruthy();
  });

  it('saves who the user is', async () => {
    const app = await inResume();
    await inSettings(app);
    await to(app, /^About you/);
    const place = field('Place');
    await app.user.clear(place);
    await app.user.type(place, 'Mumbai');
    await app.user.click(button('Save'));
    await waitFor(() =>
      expect(named(app, 'about_save')).toMatchObject([{ name: 'Sam Carter', place: 'Mumbai' }]),
    );
  });

  it('adds a kind of role and a skill, and turns a close skill off', async () => {
    const app = await inResume();
    await inSettings(app);
    await to(app, /^Kinds of role/);
    await app.user.click(button('Add a kind of role'));
    await app.user.type(field('Kind of role'), 'Data Scientist');
    await app.user.keyboard('{Enter}');
    await waitFor(() =>
      expect(named(app, 'kind_save')).toEqual([{ id: null, name: 'Data Scientist', about: '' }]),
    );
    await app.user.click(button('Back to Resume'));
    await to(app, /^Skills/);
    await app.user.type(field('A skill of yours'), 'Go{Enter}');
    await waitFor(() => expect(named(app, 'skill_save')).toEqual([{ name: 'Go' }]));
    await app.user.click(pane().getByRole('switch', { name: 'List Java' }));
    await waitFor(() =>
      expect(named(app, 'skill_strike')).toEqual([{ name: 'Java', struck: true }]),
    );
  });
});

describe('while the Mac does not answer', () => {
  it('can be read, and changes nothing', async () => {
    const app = await inResume({ device: PHONE }, 390);
    await openEntry(app);
    app.engine.stop();
    await waitFor(() => expect(button('Edit details')).toHaveProperty('disabled', true));
    expect(button('Add a highlight by hand')).toHaveProperty('disabled', true);
    expect(pane().getAllByRole('article')).toHaveLength(2);
  });
});

/* ---------- what a real browser and a real phone turned up ---------- */

const focused = () => document.activeElement as HTMLElement;
const inDialog = () => dialog().contains(focused()) && focused() !== dialog();
const card = (name = 'Invoice import') => within(pane().getByRole('article', { name }));
const back = () => window.talaria!.handleBack();

describe('focus after what was pressed has gone', () => {
  it('goes to the next control of the highlight after Skip', async () => {
    const app = await inResume();
    await openTelling(app);
    await app.user.click(card().getByRole('button', { name: 'Skip this question' }));
    await waitFor(() => expect(focused().closest('article')?.ariaLabel).toBe('Invoice import'));
  });

  it('stays in the highlight after answering', async () => {
    const app = await inResume();
    await openTelling(app);
    await app.user.type(card().getByRole('textbox'), 'About 200');
    await app.user.click(card().getByRole('button', { name: 'Add' }));
    await waitFor(() => expect(named(app, 'tell')).toHaveLength(1));
    await waitFor(() => expect(focused().closest('article')?.ariaLabel).toBe('Invoice import'));
  });

  it('goes to the field on Change, and stays in the highlight after No', async () => {
    const app = await inResume();
    await openTelling(app);
    await app.user.click(card().getByRole('button', { name: 'Change' }));
    await waitFor(() => expect(focused().getAttribute('aria-label')).toBe('Your estimate'));
    await app.user.click(card().getByRole('button', { name: 'Cancel' }));
    await waitFor(() => expect(focused().textContent).toContain('Change'));
    await app.user.click(card().getByRole('button', { name: /^No,/ }));
    await waitFor(() => expect(card().queryByText(/^Estimate/)).toBeNull());
    await waitFor(() => expect(focused().closest('article')?.ariaLabel).toBe('Invoice import'));
  });

  it('goes to the next line after Take out', async () => {
    const app = await inResume();
    await openPage(app);
    await app.user.click(button(/^Edit line: Cut order search/));
    await app.user.click(button('Take out'));
    await waitFor(() =>
      expect(focused().getAttribute('aria-label')).toMatch(/^Edit line: Built plot booking/),
    );
  });

  it('goes to the next item on the list when one is dismissed', async () => {
    const gap = (id: string, name: string) => ({ id, name, question: '?', jobs: 2, of: 5 });
    const app = await inResume({ resume: { gaps: [gap('g1', 'Testing'), gap('g2', 'Queues')] } });
    await app.user.click(within(main()).getByRole('button', { name: 'Dismiss Testing' }));
    // Its row, not its button that dismisses.
    await waitFor(() => expect(focused().textContent).toContain('Queues'));
    expect(harmless()).toBe(true);
  });

  it('comes back to the screen when a telling closes and its opener has gone', async () => {
    const app = await inResume({ resume: { fresh: true } });
    await app.user.click(within(main()).getByRole('button', { name: 'Tell it about your work' }));
    await screen.findByRole('log').catch(() => {});
    await app.user.type(field('Tell it about your work'), 'I ran the newsletter');
    await app.user.click(button('Tell it'));
    await waitFor(() => expect(named(app, 'tell')).toHaveLength(1));
    await settle();
    await app.user.click(button('Close'));
    await waitFor(() => expect(main().contains(focused())).toBe(true));
  });

  it('stays in settings after removing a skill or a kind, and after saving About you', async () => {
    const app = await inResume();
    fireEvent.keyDown(window, { key: ',', metaKey: true });
    await screen.findByRole('dialog', { name: 'Settings' });
    await app.user.click(within(dialog()).getByRole('button', { name: /^Resume/ }));

    await app.user.click(await within(dialog()).findByRole('button', { name: /^Skills/ }));
    await app.user.click(button('Remove Docker'));
    await waitFor(() => expect(pane().queryByRole('button', { name: 'Remove Docker' })).toBeNull());
    await waitFor(() => expect(inDialog()).toBe(true));
    await settle();

    await app.user.click(button('Back to Resume'));
    await app.user.click(button(/^Kinds of role/));
    await app.user.click(button(/^Data Engineer/));
    await app.user.click(button('Remove'));
    await app.user.click(
      within(screen.getByRole('dialog', { name: 'Remove this kind of role?' })).getByRole(
        'button',
        {
          name: 'Remove',
        },
      ),
    );
    await waitFor(() =>
      expect(pane().queryByRole('button', { name: /^Data Engineer/ })).toBeNull(),
    );
    await waitFor(() => expect(focused().textContent).toContain('Software Engineer'));
    await settle();

    await app.user.click(button('Back to Resume'));
    await app.user.click(button(/^About you/));
    await app.user.type(field('Place'), ' West');
    await app.user.click(button('Save'));
    await waitFor(() => expect(named(app, 'about_save')).toHaveLength(1));
    await waitFor(() => expect(inDialog()).toBe(true));
  });
});

describe('more that the browser found', () => {
  it('sends another telling at once while the screen still catches up', async () => {
    const app = await inResume();
    await openTelling(app);
    const release = app.engine.hold('home');
    await app.user.type(field('Tell it about your work'), 'first');
    await app.user.click(button('Tell it'));
    await waitFor(() => expect(named(app, 'tell')).toHaveLength(1));
    expect(field('Tell it about your work').value).toBe('');
    await app.user.type(field('Tell it about your work'), 'second');
    await app.user.click(button('Tell it'));
    await waitFor(() => expect(named(app, 'tell')).toHaveLength(2));
    release();
  });

  it('opens telling, not settings, when work is what is missing', async () => {
    const app = await inResume({
      resume: { fresh: true, missing: 'Tell Talaria about some of your work first.' },
    });
    const notice = within(main()).getByText(/about some of your work/).parentElement!;
    await app.user.click(within(notice).getByRole('button', { name: 'Tell it about your work' }));
    expect(await screen.findByRole('dialog', { name: 'Tell it about your work' })).toBeTruthy();
  });

  it('keeps the capitals of a date', async () => {
    const app = await inResume({ resume: { general: { at: '2026-12-21T09:00' } } });
    await openPage(app);
    expect(dialog().textContent).toContain('Made Mon 21 Dec');
  });

  it('says today of what the engine made today', async () => {
    const app = await inResume();
    await openPage(app);
    expect(dialog().textContent).toContain('Made today at 09:12');
  });

  it('can remove a telling that failed', async () => {
    const app = await inResume({
      resume: {
        tellings: [
          {
            id: 't9',
            at: '2026-12-26T10:00',
            text: 'something',
            with: null,
            state: 'failed',
            answer: 'The AI did not answer.',
            undoable: false,
            entries: [],
          },
        ],
      },
    });
    await openTelling(app);
    expect(button('Try again')).toBeTruthy();
    await app.user.click(button('Remove what was not taken in'));
    await waitFor(() => expect(named(app, 'telling_undo')).toEqual([{ id: 't9' }]));
  });

  it('has no suggestion ask a question before it is kept, and counts suggestions', async () => {
    const suggested = (id: string) =>
      highlight({
        id,
        entry: 'e9',
        title: `Idea ${id}`,
        did: 'Did it',
        mark: 'suggested',
        question: 'How many used it?',
      });
    const app = await inResume({
      resume: {
        entries: [
          entry({ id: 'e9', name: 'Tidepool', highlights: [suggested('a'), suggested('b')] }),
        ],
      },
    });
    const rowText = within(region('Your work')).getByRole('button', { name: /^Tidepool/ });
    expect(rowText.textContent).toContain('2 suggestions');
    expect(rowText.textContent).not.toContain('highlights');
    await open(app, /^Tidepool/);
    expect(pane().queryByText('How many used it?')).toBeNull();
  });

  it('goes on asking for as long as something is being read', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    try {
      const app = await inResume();
      await openTelling(app);
      await app.user.type(field('Tell it about your work'), 'I wrote the nightly reports');
      await app.user.click(button('Tell it'));
      await pane().findByText('Working out your highlights');
      await vi.advanceTimersByTimeAsync(45_000);
      // No change event comes.
      app.engine.resume.answer();
      await vi.advanceTimersByTimeAsync(10_000);
      expect(pane().getByRole('article', { name: 'Nightly reports' })).toBeTruthy();
    } finally {
      vi.useRealTimers();
    }
  });
});

describe('forms inside an item', () => {
  it('closes only the details on Escape, keeping what was typed', async () => {
    const app = await inResume();
    await openEntry(app);
    await app.user.click(button('Edit details'));
    await app.user.type(field('Place'), ' West');
    await app.user.keyboard('{Escape}');
    expect(screen.getByRole('dialog')).toBeTruthy();
    expect(pane().queryByRole('textbox', { name: 'Place' })).toBeNull();
    await app.user.click(button('Edit details'));
    expect(field('Place').value).toBe('Pune West');
  });

  it('has one highlight form at a time, each keeping what was typed', async () => {
    const app = await inResume();
    await openEntry(app);
    await app.user.click(card().getByRole('button', { name: /^Edit Result/ }));
    await app.user.type(field('Result'), 'half');
    await app.user.click(card('Faster order search').getByRole('button', { name: /^Edit Before/ }));
    expect(pane().getAllByRole('form', { name: /^Edit / })).toHaveLength(1);
    await app.user.keyboard('{Escape}');
    expect(pane().queryByRole('form', { name: /^Edit / })).toBeNull();
    expect(screen.getByRole('dialog')).toBeTruthy();
    await app.user.click(card().getByRole('button', { name: /^Edit Result/ }));
    expect(field('Result').value).toBe('half');
  });

  it('closes an open form on Back before the sheet', async () => {
    const app = await inResume({ device: PHONE }, 390);
    await openEntry(app);
    await app.user.click(card().getByRole('button', { name: /^Edit Result/ }));
    back();
    await waitFor(() => expect(pane().queryByRole('form', { name: /^Edit / })).toBeNull());
    expect(screen.getByRole('dialog')).toBeTruthy();
    back();
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  });
});

describe('About you', () => {
  async function inAbout(app: App) {
    fireEvent.keyDown(window, { key: ',', metaKey: true });
    await screen.findByRole('dialog', { name: 'Settings' });
    await app.user.click(within(dialog()).getByRole('button', { name: /^Resume/ }));
    await app.user.click(await within(dialog()).findByRole('button', { name: /^About you/ }));
  }

  it('says a wrong address beside its field, and keeps unsaved words over Back', async () => {
    const app = await inResume();
    await inAbout(app);
    await app.user.clear(field('Email'));
    await app.user.type(field('Email'), 'sam');
    await app.user.click(button('Save'));
    expect(pane().getByRole('alert').textContent).toContain('address');
    expect(named(app, 'about_save')).toEqual([]);
    await app.user.click(button('Back to Resume'));
    await app.user.click(button(/^About you/));
    expect(field('Email').value).toBe('sam');
  });

  it('is found by searching for what it holds', async () => {
    const app = await inResume();
    fireEvent.keyDown(window, { key: ',', metaKey: true });
    await screen.findByRole('dialog', { name: 'Settings' });
    for (const word of ['email', 'phone', 'links', 'name']) {
      const search = pane().getByRole('searchbox', { name: 'Search settings' });
      await app.user.clear(search);
      await app.user.type(search, word);
      expect(pane().getAllByRole('button', { name: /Resume/ }).length).toBeGreaterThan(0);
    }
  });
});

describe('on a phone', () => {
  const onPhone = (options: FakeOptions = {}) => inResume({ device: PHONE, ...options }, 390);
  const scrolled = () => vi.spyOn(Element.prototype, 'scrollIntoView');

  it('brings the newest telling into view when the sheet opens, on sending and answered', async () => {
    const spy = scrolled();
    const app = await onPhone();
    await openTelling(app);
    const turns = () => spy.mock.contexts.filter((e) => (e as Element).matches('.r-turn')).length;
    await waitFor(() => expect(turns()).toBeGreaterThan(0));
    let before = turns();
    await app.user.type(field('Tell it about your work'), 'more');
    await app.user.click(button('Tell it'));
    await waitFor(() => expect(turns()).toBeGreaterThan(before));
    before = turns();
    app.engine.resume.answer();
    app.engine.changed();
    await waitFor(() => expect(turns()).toBeGreaterThan(before));
    spy.mockRestore();
  });

  it('opens telling on Tell, whatever tab was left', async () => {
    const app = await onPhone();
    await openTelling(app);
    await app.user.click(pane().getByRole('radio', { name: 'Highlights' }));
    await app.user.click(button('Close'));
    await settle();
    await openTelling(app);
    expect(pane().getByRole('radio', { name: 'Tell' }).getAttribute('aria-checked')).toBe('true');
  });

  it('keeps the sheet’s footer out of the way of a form with its own buttons', () => {
    expect(readFileSync('src/lib/design/resume.css', 'utf8')).toMatch(
      /body\.is-phone \.modal:has\(\.r-inline:focus-within\) \.mf \{\s*display: none;/,
    );
  });

  it('does not press lines on the drawing, which opens large', async () => {
    const app = await onPhone();
    await openPage(app);
    expect(pane().queryAllByRole('button', { name: /^Edit line:/ })).toHaveLength(0);
    const large = button('Show the page larger');
    await app.user.click(large);
    expect(button('Show the whole page').getAttribute('aria-pressed')).toBe('true');
  });

  it('adds no folder where the Mac is not the engine’s kind of computer', async () => {
    const app = await onPhone({ engine: { platform: 'other' } });
    await openTelling(app);
    expect(pane().queryByRole('button', { name: 'Add a folder' })).toBeNull();
  });

  it('says the whole figure on a small card', async () => {
    const { resume } = await import('./index');
    expect(resume.miniLabel!({ unit: 'resumes' } as never)).toBe('resumes tailored this week');
  });
});

describe('pressing near a line on an iPad', () => {
  it('opens the nearest line', async () => {
    const app = await inResume({}, 834);
    await openPage(app);
    const paper = dialog().querySelector<HTMLElement>('.r-paper')!;
    paper.getBoundingClientRect = () => ({ left: 0, top: 0, width: 612, height: 792 }) as DOMRect;
    const line = button(/^Edit line: Cut order search/);
    const below = Number.parseFloat(line.style.top) + Number.parseFloat(line.style.height) / 2;
    fireEvent.click(paper, { clientX: 200, clientY: (below / 100) * 792 + 6, detail: 1 });
    expect(await pane().findByRole('form', { name: 'Edit line' })).toBeTruthy();
  });
});

describe('what stays where it is', () => {
  it('keeps a highlight in its place when its question is answered', async () => {
    const h = (id: string, more = {}) => highlight({ id, title: `Story ${id}`, did: 'x', ...more });
    const app = await inResume({
      resume: {
        entries: [
          entry({
            id: 'e1',
            name: 'Maplewood',
            highlights: [h('a'), h('b', { question: 'How many?' })],
          }),
        ],
      },
    });
    await openEntry(app);
    const order = () =>
      pane()
        .getAllByRole('article')
        .map((a) => a.ariaLabel);
    expect(order()).toEqual(['Story a', 'Story b']);
    app.engine.resume.act('highlight_mark', { id: 'b', mark: 'changed' });
    app.engine.changed();
    await waitFor(() => expect(card('Story b').getByText('Changed')).toBeTruthy());
    expect(order()).toEqual(['Story a', 'Story b']);
  });

  it('brings the progress into view when made again from far down', async () => {
    const spy = vi.spyOn(Element.prototype, 'scrollIntoView');
    const app = await inResume();
    await openPage(app);
    await app.user.click(button('Make again'));
    await pane().findByText('Making your resume');
    await waitFor(() =>
      expect(spy.mock.contexts.some((e) => (e as Element).matches('.r-page'))).toBe(true),
    );
    spy.mockRestore();
  });

  it('calls a tailored page with no company or title what it is', async () => {
    const app = await inResume({
      resume: { tailored: [page({ id: 'p7', name: '', posting: 'Someone who writes Go.' })] },
    });
    await open(app, /^Tailored resume/);
    expect(pane().getByRole('heading', { name: 'Tailored resume' })).toBeTruthy();
    expect(dialog().textContent).not.toContain('General resume');
  });
});

describe('a close skill in settings', () => {
  it('is turned off by pressing anywhere on its row', async () => {
    const app = await inResume();
    fireEvent.keyDown(window, { key: ',', metaKey: true });
    await screen.findByRole('dialog', { name: 'Settings' });
    await app.user.click(within(dialog()).getByRole('button', { name: /^Resume/ }));
    await app.user.click(await within(dialog()).findByRole('button', { name: /^Skills/ }));
    await app.user.click(pane().getByText(/Typed, compiled services/));
    await waitFor(() =>
      expect(named(app, 'skill_strike')).toEqual([{ name: 'Java', struck: true }]),
    );
  });
});

describe('a line’s bold words', () => {
  it('are edited as plain text and kept', async () => {
    const app = await inResume();
    await openPage(app);
    await app.user.click(button(/^Edit line: Built an invoice importer/));
    const box = field('Line under Maplewood');
    expect(box.value).toBe('Built an invoice importer in Rust that replaced daily hand entry');
    await app.user.type(box, ' for suppliers{Enter}');
    await waitFor(() =>
      expect(named(app, 'line_save')).toMatchObject([
        {
          text: 'Built an invoice importer in **Rust** that replaced daily hand entry for suppliers',
        },
      ]),
    );
  });

  it('can be made and unmade for what is selected', async () => {
    const app = await inResume();
    await openPage(app);
    await app.user.click(button(/^Edit line: Cut order search/));
    const box = field('Line under Maplewood');
    (box as unknown as HTMLTextAreaElement).setSelectionRange(0, 3);
    await app.user.click(button('Bold'));
    await app.user.click(button('Save'));
    await waitFor(() =>
      expect(named(app, 'line_save')).toMatchObject([
        { text: '**Cut** order search from 8 seconds to under 1 for 40 daily users' },
      ]),
    );
  });
});

/* ---------- the retest ---------- */

/** A button that only opens something, so that a Return on it changes nothing. */
const harmless = () =>
  !focused().matches('button') || focused().matches('[data-opener], [data-edit]');

describe('focus never lands on a button that changes something', () => {
  it.each(['Keep', 'Drop'])('goes to the field for changes after %s', async (which) => {
    const app = await inResume();
    await openPage(app);
    await app.user.type(field('Say what to change'), 'Lead with payments');
    await app.user.click(button('Change'));
    await pane().findByRole('region', { name: 'Change to decide on' });
    await app.user.click(button(which));
    await waitFor(() => expect(focused()).toBe(field('Say what to change')));
  });

  it.each(['press', 'key'])('goes to the change to decide on once asked for, by %s', async (by) => {
    const app = await inResume();
    await openPage(app);
    await app.user.type(field('Say what to change'), 'Lead with payments');
    if (by === 'press') await app.user.click(button('Change'));
    else await app.user.keyboard('{Meta>}{Enter}{/Meta}');
    await waitFor(() => expect(focused().ariaLabel).toBe('Change to decide on'));
  });

  it('goes to the next highlight’s own name after one is removed', async () => {
    const app = await inResume();
    await openEntry(app);
    await app.user.click(card().getByRole('button', { name: /^Edit Result/ }));
    await app.user.click(button('Remove'));
    await waitFor(() => expect(focused().textContent).toBe('Faster order search'));
  });

  it('goes to the heading after a skill is removed', async () => {
    const app = await inResume();
    fireEvent.keyDown(window, { key: ',', metaKey: true });
    await screen.findByRole('dialog', { name: 'Settings' });
    await app.user.click(within(dialog()).getByRole('button', { name: /^Resume/ }));
    await app.user.click(await within(dialog()).findByRole('button', { name: /^Skills/ }));
    await app.user.click(button('Remove Docker'));
    await waitFor(() => expect(focused().textContent).toBe('Skills'));
    expect(focused().matches('h3')).toBe(true);
  });

  it('goes to the heading when the last gap is dismissed from a list of them', async () => {
    const app = await inResume();
    await app.user.click(within(main()).getByRole('button', { name: 'Dismiss Automated tests' }));
    await waitFor(() => expect(main().contains(focused())).toBe(true));
    expect(harmless()).toBe(true);
  });

  it('stays in the highlight after a changed estimate is accepted with Return', async () => {
    const app = await inResume();
    await openTelling(app);
    await app.user.click(card().getByRole('button', { name: 'Change' }));
    const input = card().getByRole('textbox', { name: 'Your estimate' });
    await waitFor(() => expect(focused()).toBe(input));
    await app.user.clear(input);
    await app.user.type(input, 'about 8 hours a day{Enter}');
    await card().findByText(/Estimate you accepted/);
    await waitFor(() => expect(focused().closest('article')?.ariaLabel).toBe('Invoice import'));
    expect(harmless()).toBe(true);
  });

  it('keeps the focus in the field of Change whatever is read meanwhile', async () => {
    const app = await inResume();
    await openEntry(app);
    await app.user.click(card().getByRole('button', { name: 'Change' }));
    app.engine.changed();
    await settle();
    expect(focused().getAttribute('aria-label')).toBe('Your estimate');
  });
});

describe('what else the retest found', () => {
  it('offers no taking out of the headline', async () => {
    const app = await inResume({
      resume: {
        general: {
          sections: [
            {
              title: 'Headline',
              lines: [
                {
                  id: 'headline',
                  text: 'Backend Engineer',
                  under: 'Headline',
                  entry: null,
                  highlight: null,
                  editable: true,
                  pinned: false,
                },
              ],
            },
          ],
        },
      },
    });
    await openPage(app);
    await app.user.click(button('Edit line: Backend Engineer'));
    expect(pane().queryByRole('button', { name: 'Take out' })).toBeNull();
  });

  it('says only that a number was the user’s own', async () => {
    const own = highlight({
      id: 'h1',
      title: 'Invoice import',
      estimate: { text: 'about 8 hours a day', working: 'Your own number', accepted: true },
    });
    const app = await inResume({
      resume: { entries: [entry({ id: 'e1', name: 'Maplewood', highlights: [own] })] },
    });
    await openEntry(app);
    expect(dialog().textContent).toContain('Your own number: about 8 hours a day');
    expect(dialog().textContent).not.toContain('from Your own number');
  });

  it('says so when a change is only to the bold', async () => {
    const app = await inResume({
      resume: {
        general: {
          change: {
            asked: 'Do not bold Rust',
            working: false,
            failed: null,
            note: null,
            lines: [{ was: 'Built it in **Rust**', now: 'Built it in Rust' }],
          },
        },
      },
    });
    await openPage(app);
    const change = within(pane().getByRole('region', { name: 'Change to decide on' }));
    expect(change.getByText('Only the bold words change.')).toBeTruthy();
    expect(change.getByText('Rust', { selector: 'del strong' })).toBeTruthy();
  });

  it('says a struck skill is off the pages', async () => {
    const app = await inResume();
    await openPage(app);
    await app.user.click(button('Strike Java'));
    expect(await pane().findByText('Struck. It is off your pages.')).toBeTruthy();
  });

  it('types a line with bold words anew as plain', async () => {
    const app = await inResume();
    await openPage(app);
    await app.user.click(button(/^Edit line: Built an invoice importer/));
    const box = field('Line under Maplewood') as unknown as HTMLTextAreaElement;
    await app.user.type(box, 'Moved billing to one service', {
      initialSelectionStart: 0,
      initialSelectionEnd: box.value.length,
    });
    await app.user.click(button('Save'));
    await waitFor(() =>
      expect(named(app, 'line_save')).toMatchObject([{ text: 'Moved billing to one service' }]),
    );
  });
});

/* ---------- the phone's retest ---------- */

describe('with a phone’s keyboard', () => {
  const onPhone = (options: FakeOptions = {}) => inResume({ device: PHONE, ...options }, 390);
  const resize = () => window.dispatchEvent(new Event('resize'));

  it('brings the newest telling back into view as the screen shrinks, unless moved', async () => {
    const spy = vi.spyOn(Element.prototype, 'scrollIntoView');
    const app = await onPhone();
    await openTelling(app);
    const turns = () => spy.mock.contexts.filter((e) => (e as Element).matches('.r-turn')).length;
    await waitFor(() => expect(turns()).toBeGreaterThan(0));
    const before = turns();
    resize();
    await waitFor(() => expect(turns()).toBeGreaterThan(before));
    fireEvent.touchMove(dialog().querySelector('.mbody')!, { touches: [{ clientY: 1 }] });
    const after = turns();
    resize();
    await new Promise((r) => setTimeout(r, 30));
    expect(turns()).toBe(after);
    spy.mockRestore();
  });

  it('hides the footer only while the keyboard is up', () => {
    const css = readFileSync('src/lib/design/resume.css', 'utf8');
    expect(css).toMatch(
      /:root\[data-keyboard\] body\.is-phone \.modal:has\(\.r-inline:focus-within\) \.mf/,
    );
    expect(css).not.toMatch(/(^|\n)body\.is-phone \.modal:has\(\.r-inline:focus-within\) \.mf/);
  });

  it('closes the enlarged page on Back before the sheet, and has a Close', async () => {
    const app = await onPhone();
    await openPage(app);
    await app.user.click(button('Show the page larger'));
    back();
    await waitFor(() => expect(button('Show the page larger')).toBeTruthy());
    expect(screen.getByRole('dialog')).toBeTruthy();
    await app.user.click(button('Show the page larger'));
    await app.user.click(button('Close the large page'));
    expect(button('Show the page larger')).toBeTruthy();
  });

  it('shows what is bold above the field, so the buttons do not move under the keyboard', async () => {
    const app = await onPhone();
    await openPage(app);
    await app.user.click(
      within(pane().getByRole('list', { name: 'Lines on the page' })).getByRole('button', {
        name: /invoice importer/,
      }),
    );
    const preview = dialog().querySelector('.r-preview')!;
    const box = dialog().querySelector('.r-editor textarea')!;
    expect(preview.compareDocumentPosition(box) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });
});

describe('a change that failed', () => {
  it('can be asked for again in the same words', async () => {
    const app = await inResume({
      resume: {
        general: {
          change: {
            asked: 'Shorter summary',
            working: false,
            failed: 'The AI did not answer.',
            note: null,
            lines: [],
          },
        },
      },
    });
    await openPage(app);
    await app.user.click(button('Try again'));
    await waitFor(() =>
      expect(named(app, 'change_say')).toEqual([{ id: 'p1', text: 'Shorter summary' }]),
    );
  });
});

describe('said once', () => {
  it('names a tailored resume with no job only in its heading', async () => {
    const app = await inResume({
      resume: { tailored: [page({ id: 'p7', name: '', posting: 'Someone who writes Go.' })] },
    });
    await open(app, /^Tailored resume/);
    expect(dialog().textContent?.match(/Tailored resume/g)).toHaveLength(1);
  });
});
