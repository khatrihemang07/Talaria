/** Resume's screens, at the level of what the user sees and does. */
import { fireEvent, screen, waitFor, within } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { type FakeOptions, fakeEngine, PHONE } from '../../test/fake-engine';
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

  it('says why it could not be made, and tries again', async () => {
    const app = await inResume({
      resume: { general: { state: 'failed', note: 'The AI did not answer.', sections: [] } },
    });
    await open(app, /^Software Engineer/);
    expect((await pane().findByRole('alert')).textContent).toContain('The AI did not answer.');
    await app.user.click(button('Try again'));
    await waitFor(() => expect(named(app, 'make_again')).toEqual([{ id: 'p1' }]));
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
