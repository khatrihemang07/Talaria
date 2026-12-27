/** Auto Apply's screens: the list, adding links, the questions, each reason to stop, the settings. */
import { fireEvent, screen, waitFor, within } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';
import { applyJob, applyJobs, applyWaiting, manyFacts } from '../../test/fake-apply';
import { type FakeOptions, fakeEngine, PHONE } from '../../test/fake-engine';
import { changes, places, renderApp, settle, waitingList } from '../../test/render';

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
const row = (name: RegExp) => screen.getByRole('button', { name });
const dialog = () => screen.getByRole('dialog');
const pane = () => within(dialog());
const button = (name: string | RegExp) => pane().getByRole('button', { name });
const main = () => dialog().querySelector<HTMLButtonElement>('.mf [data-main]');
const footer = () => [...dialog().querySelectorAll('.mf button')].map((b) => b.textContent?.trim());
const region = (name: string) => screen.getByRole('region', { name });
async function open(app: App, name: RegExp) {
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

describe('the list', () => {
  it('has what is running first, then what needs you, what is queued and the rest', async () => {
    await inApply();
    const headings = screen.getAllByRole('heading', { level: 2 }).map((h) => h.textContent);
    expect(headings).toEqual(['Running', 'Needs you', 'Queued', 'Earlier']);
    expect(within(region('Running')).getByText('Frontend Engineer at Lumen Labs')).toBeTruthy();
    expect(within(region('Needs you')).getByText('2 questions')).toBeTruthy();
  });

  it('names a job by its site until the posting is read', async () => {
    await inApply();
    expect(within(region('Queued')).getByText('boards.example.org')).toBeTruthy();
  });

  it('flags only what has gone wrong', async () => {
    await inApply();
    expect(row(/Data Engineer at Marlow/).textContent).toContain('Stuck');
    expect(row(/Support Engineer at Bluestem/).textContent).toContain('Not confirmed');
    expect(row(/UI Engineer at Harbor Co/).querySelector('.flag')).toBeNull();
  });

  it('asks the engine for one filter, and for more a page at a time', async () => {
    const app = await inApply({ apply: { page: 5 } });
    await app.user.click(screen.getByRole('button', { name: 'Show more' }));
    await waitFor(() => expect(reads(app.engine, 'list').length).toBeGreaterThan(2));
    await app.user.click(screen.getByRole('radio', { name: 'Over' }));
    await screen.findByRole('region', { name: 'Over' });
    expect(screen.queryByRole('region', { name: 'Queued' })).toBeNull();
    expect(screen.queryByRole('button', { name: /2 questions/ })).toBeNull();
  });

  it('reads a job only when it is opened', async () => {
    const app = await inApply();
    expect(reads(app.engine, 'job')).toHaveLength(0);
    await open(app, /UI Engineer at Harbor Co/);
    expect(reads(app.engine, 'job').length).toBeGreaterThan(0);
    expect(pane().getByRole('heading', { name: 'UI Engineer' })).toBeTruthy();
    expect(reads(app.engine, 'picture').length).toBeGreaterThan(0);
  });

  it('says it is paused and resumes', async () => {
    const app = await inApply({ apply: { paused: true } });
    expect(screen.getByText(/Paused/)).toBeTruthy();
    await app.user.click(screen.getByRole('button', { name: 'Resume' }));
    await waitFor(() => expect(named(app.engine, 'resume')).toHaveLength(1));
    await waitFor(() => expect(screen.queryByText(/Paused/)).toBeNull());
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
    expect(screen.getByRole('heading', { name: 'No jobs yet' })).toBeTruthy();
    await app.user.click(
      within(screen.getByRole('main')).getByRole('button', { name: 'Add links' }),
    );
    expect(await screen.findByRole('dialog', { name: 'Add links' })).toBeTruthy();
  });

  it.each([
    ['Needs you', 'Nothing needs you'],
    ['Queued', 'Nothing is queued'],
    ['Applied', 'Nothing applied yet'],
    ['Over', 'Nothing is over'],
  ])('says so when %s is empty', async (filter, title) => {
    const app = await inApply({ apply: { jobs: [] } });
    await app.user.click(screen.getByRole('radio', { name: filter }));
    expect(await screen.findByRole('heading', { name: title })).toBeTruthy();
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
    await app.user.click(button('Add 2 jobs'));
    await screen.findByText('Added 2 jobs.');
    expect(named(app.engine, 'add')).toEqual([
      {
        links: 'https://a.example/1 and https://b.example/2',
        review: true,
        tailor: false,
        resume: 'r2',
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
    await app.user.click(button('Add 1 job'));
    await screen.findByText('Added 1 job.');
    expect(named(app.engine, 'add')).toEqual([
      { links: 'https://a.example/1', review: false, tailor: true, resume: null },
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
    await app.user.click(button('Add jobs'));
    expect(pane().getByRole('alert').textContent).toContain('Paste at least one link.');
    await app.user.type(pane().getByRole('textbox', { name: 'Links' }), 'no link here');
    await app.user.click(button('Close'));
    await settle();
    await form(app);
    expect(pane().getByRole<HTMLTextAreaElement>('textbox', { name: 'Links' }).value).toBe(
      'no link here',
    );
    await app.user.click(button('Add jobs'));
    expect((await pane().findByRole('alert')).textContent).toContain('There is no link in that.');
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
    expect(button('Add 1 job')).toBeTruthy();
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

  it('to be reviewed is sent only on purpose', async () => {
    const app = await at(/UI Engineer at Harbor Co/);
    expect(main()!.textContent?.trim()).toBe('Send application');
    expect(main()!.dataset.deliberate).toBeDefined();
    expect(pane().getByText('Full name').closest('details')!.open).toBe(true);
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
        { resume: 'Frontend', resumeWhy: why, resumeFile: true, pages: [], answers: [] },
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
    expect(footer()).toEqual(['Tell the agent', 'Try again', 'Open the page']);
    await app.user.click(button('Tell the agent'));
    expect(pane().getByRole('alert').textContent).toContain('Say what it should do differently.');
    await app.user.type(
      pane().getByRole('textbox', { name: 'What should it do differently?' }),
      'Type the date as 1 February',
    );
    await done(app, 'tell', { id: 'stuck', text: 'Type the date as 1 February' }, 'Tell the agent');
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

  it('at a company that takes no more can be tried later', async () => {
    const app = await at(/Cloud Engineer at Vantage/);
    await done(app, 'try_again', { id: 'limit' }, 'Try again');
  });

  it('the user dropped can be taken up again', async () => {
    const app = await at(/Systems Engineer at Juniper/);
    expect(main()!.textContent?.trim()).toBe('Apply after all');
    await done(app, 'try_again', { id: 'dropped' }, 'Apply after all');
  });

  it('lists the answers it chose with why, and folds the rest', async () => {
    await at(/Product Engineer at Fernhill/);
    const chosen = within(pane().getByRole('region', { name: 'Answers it chose' }));
    expect(chosen.getByText('Company website')).toBeTruthy();
    expect(chosen.getByText('Your resume lists two TypeScript projects.')).toBeTruthy();
    expect(chosen.queryByText('Full name')).toBeNull();
    expect(pane().getByText('Full name').closest('details')!.open).toBe(false);
    expect(pane().getByText(/I agree to the processing/)).toBeTruthy();
  });

  it('reads pictures one at a time when they are shown, and enlarges one', async () => {
    const app = await at(/Product Engineer at Fernhill/);
    expect(reads(app.engine, 'picture')).toHaveLength(0);
    const release = app.engine.hold('module_query');
    await app.user.click(pane().getByText('Pictures of the pages'));
    await waitFor(() => expect(reads(app.engine, 'picture')).toHaveLength(1));
    release();
    await waitFor(() => expect(reads(app.engine, 'picture')).toHaveLength(2));
    const first = await pane().findByRole('button', { name: 'Enlarge page 1' });
    await app.user.click(first);
    expect(first.getAttribute('aria-pressed')).toBe('true');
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
    expect(button('Tell the agent').matches(':disabled')).toBe(true);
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

  it.each([
    ['closed', 'The posting is closed'],
    ['captcha', 'Asks for a check only you can do'],
    ['unclear', 'Sent, but nothing confirms it'],
    ['questions', '3 questions for you'],
  ] as const)('does not say %s twice', async (stop, line) => {
    const jobs = [applyJob({ id: 'a', stop, title: 'Tester', company: 'Acme', line })];
    await at(/Tester at Acme/, { apply: { jobs } });
    const stands = pane().getByRole('region', { name: 'Where it stands' });
    expect(within(stands).queryByText(line, { selector: 'p:not(.sub)' })).toBeNull();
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
