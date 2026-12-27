/** The fake engine's Auto Apply, with invented jobs: every state and every reason to stop. */
import type {
  ApplyAnswer,
  ApplyFact,
  ApplyFilter,
  ApplyGiven,
  ApplyJob,
  ApplyLimits,
  ApplyList,
  ApplyProfile,
  ApplyQuestion,
  ApplyRow,
  ApplyStop,
  ApplyWaiting,
} from '../modules/apply/types';

/** A small invented page, as the picture of one. */
export const PICTURE = [
  'UklGRl4CAABXRUJQVlA4IFICAADwKACdASrwAEABPtFgqU6oJaQiJvL7+QAaCWlu4W/RHLH++mfqd/cPZIsAYqP6',
  'AU4D1HngOUACwJyVWf3S7CwdMOVyQkH61jn4Uf3S7C9LfAbu9/x2Fg6T9hWYuOh7D9sdUbwsZMYidR7b1DJ0wRl7',
  'FANQPPal5hRl7GD0Uowg4+RRFcH/IAWEg+I5uq4x6hmiBELEjnbuYG1CVM5VQZX9JAEcuKuTno4PqvjHqGbhLRq5',
  '3Ws6K+XUg6S9jB6JEB/2S/AX8weiinLc1YQv+vWejRzwkJB8OeCp+Tm14bBBZayZ4wlnLCMvYkCy4fIMaZaxl7GD',
  '0UowhtncyGCDN7JyTlAhTjn/oWMmMQsw1QfiV82MHol3BBqbBf4qefL2MHopRbPUHPQtGskVD05BU5iEwt6WhbuG',
  '0+8cpQKnMh8y7oJOJOSq0KklJO4vCxk4kMAA/v1eCJ/kWz//q///aLC//2okBcPUH4ybtqmrn4HCXrKTets/uZDy',
  'RUnQrLk29ZSQq8UHD1uvq1VA0biCJXDUK5p1sWXMgk9/OJGoXnTkt3rm45Qr4GRI1YHEHbJNDCbVRzmuIu0bs2Yq',
  'M2zpoDeb6np+3qVDUkH3qAi5XQCJs8pDVqbPCbU2XboBri5ATwybuNBUF+AOEvWU370fE1Ex6w4GmDL0doCibX8a',
  'Y2IDqx5Ht/rHkBPDJu1eOGm7N2AiM3XiXi+2EaZWRlMVQxydULRX6d3ZUG+7RZr4n/Eu/9cmlfd6nkXdiKPhC+nJ',
  'ZdFo30WAdcRPSoDRCiQNJAgAAAA=',
].join('');

type Detail = Partial<Omit<ApplyJob, 'row' | 'open' | 'rivals'>>;
type Job = { row: ApplyRow; detail: Detail };

const WAITS: ApplyStop[] = [
  'questions',
  'review',
  'captcha',
  'code',
  'unclear',
  'stuck',
  'pick',
  'trouble',
];

export const applyRow = (partial: Partial<ApplyRow> & Pick<ApplyRow, 'id'>): ApplyRow => {
  const stop = partial.stop ?? null;
  return {
    title: 'Software Engineer',
    company: 'Northwind',
    place: 'Pune',
    site: 'jobs.northwind.example',
    state: stop ? 'stopped' : 'queued',
    stop,
    waits: !!stop && WAITS.includes(stop),
    line: 'Waiting its turn',
    at: '2026-12-26T09:42',
    ...partial,
  };
};

export const applyJob = (partial: Parameters<typeof applyRow>[0], detail: Detail = {}): Job => ({
  row: applyRow(partial),
  detail,
});

export const applyAnswer = (partial: Partial<ApplyAnswer> = {}): ApplyAnswer => ({
  id: 'an1',
  question: 'Full name',
  value: 'Sam Quill',
  basis: 'stated',
  reason: null,
  page: 1,
  ...partial,
});

const ANSWERS: ApplyAnswer[] = [
  applyAnswer(),
  applyAnswer({ id: 'an2', question: 'Email', value: 'sam@example.com' }),
  applyAnswer({
    id: 'an3',
    question: 'How did you hear about us?',
    value: 'Company website',
    basis: 'default',
    reason: 'The link came from you, so the site is the honest choice.',
  }),
  applyAnswer({
    id: 'an4',
    question: 'Are you comfortable with TypeScript?',
    value: 'Yes',
    basis: 'supported',
    reason: 'Your resume lists two TypeScript projects.',
  }),
];

const DESCRIPTION =
  'We are looking for an engineer to build the tools our warehouse teams use every day. You will work with a small team, own what you ship and talk to the people who use it.';

const detail = (extra: Detail = {}): Detail => ({
  link: 'https://jobs.northwind.example/roles/482',
  addedAt: '2026-12-26T09:00',
  appliedAt: null,
  review: false,
  resume: 'General',
  resumeWhy: null,
  resumeFile: true,
  rule: null,
  confirmation: null,
  description: DESCRIPTION,
  answers: ANSWERS,
  consents: ['I agree to the processing of my data for this application.'],
  pages: [
    {
      number: 1,
      title: 'About you',
      site: 'jobs.northwind.example',
      at: '2026-12-26T09:40',
      picture: true,
    },
    {
      number: 2,
      title: 'Questions',
      site: 'jobs.northwind.example',
      at: '2026-12-26T09:41',
      picture: true,
    },
  ],
  steps: [
    { at: '2026-12-26T09:40', text: 'Opened the posting', trouble: false },
    { at: '2026-12-26T09:41', text: 'Filled the first page', trouble: false },
  ],
  pageOpen: true,
  ...extra,
});

export function applyJobs(): Job[] {
  return [
    applyJob(
      {
        id: 'run',
        state: 'running',
        title: 'Frontend Engineer',
        company: 'Lumen Labs',
        line: 'Filling page 2',
      },
      detail(),
    ),
    applyJob(
      {
        id: 'q1',
        stop: 'questions',
        title: 'Product Engineer',
        company: 'Fernhill',
        line: 'Needs 2 answers from you',
      },
      detail(),
    ),
    applyJob(
      {
        id: 'q2',
        stop: 'questions',
        title: 'Web Developer',
        company: 'Copperfield',
        line: 'Needs 1 answer from you',
      },
      detail({ answers: [] }),
    ),
    applyJob(
      {
        id: 'review',
        stop: 'review',
        title: 'UI Engineer',
        company: 'Harbor Co',
        line: 'Filled, waiting for you to send it',
      },
      detail({ review: true }),
    ),
    applyJob(
      {
        id: 'captcha',
        stop: 'captcha',
        title: 'Backend Engineer',
        company: 'Quarry',
        line: 'The form shows a captcha',
      },
      detail(),
    ),
    applyJob(
      {
        id: 'code',
        stop: 'code',
        title: 'Platform Engineer',
        company: 'Tidewater',
        line: 'The site mailed a code',
      },
      detail(),
    ),
    applyJob(
      {
        id: 'unclear',
        stop: 'unclear',
        title: 'Support Engineer',
        company: 'Bluestem',
        line: 'Send was pressed and nothing confirms it',
      },
      detail(),
    ),
    applyJob(
      {
        id: 'stuck',
        stop: 'stuck',
        title: 'Data Engineer',
        company: 'Marlow',
        line: 'The date field would not take a date',
      },
      detail({
        steps: [
          { at: '2026-12-26T09:12', text: 'The date field refused the date', trouble: true },
          { at: '2026-12-26T09:20', text: 'Tried again from the posting', trouble: false },
        ],
      }),
    ),
    applyJob(
      { id: 'pick1', stop: 'pick', title: 'QA Engineer', company: 'Orchard', line: 'Pick which' },
      detail({ answers: [], pages: [], steps: [], consents: [] }),
    ),
    applyJob(
      {
        id: 'pick2',
        stop: 'pick',
        title: 'Mobile Engineer',
        company: 'Orchard',
        line: 'Pick which',
      },
      detail({ answers: [], pages: [] }),
    ),
    applyJob(
      {
        id: 'trouble',
        stop: 'trouble',
        title: '',
        company: '',
        place: '',
        site: 'careers.kite.example',
        line: 'Claude did not answer',
      },
      detail({ answers: [], pages: [], steps: [], consents: [], description: '', pageOpen: false }),
    ),
    applyJob(
      { id: 'queued', title: '', company: '', place: '', site: 'boards.example.org' },
      detail({ answers: [], pages: [], steps: [], consents: [], description: '', pageOpen: false }),
    ),
    applyJob(
      {
        id: 'done',
        state: 'applied',
        title: 'Full Stack Engineer',
        company: 'Meadow',
        line: 'Applied',
        at: '2026-12-25T17:05',
      },
      detail({
        appliedAt: '2026-12-25T17:05',
        confirmation: 'Thank you. We have received your application.',
      }),
    ),
    applyJob(
      {
        id: 'closed',
        stop: 'closed',
        title: 'Design Engineer',
        company: 'Pinecrest',
        line: 'No longer taking applications',
        at: '2026-12-24T11:00',
      },
      detail({ answers: [], pages: [] }),
    ),
    applyJob(
      {
        id: 'rule',
        stop: 'not_eligible',
        title: 'Staff Engineer',
        company: 'Granite',
        line: 'Asks for 8 years',
        at: '2026-12-23T11:00',
      },
      detail({ answers: [], pages: [], rule: 'You have at least 8 years of experience.' }),
    ),
    applyJob(
      {
        id: 'limit',
        stop: 'company_limit',
        title: 'Cloud Engineer',
        company: 'Vantage',
        line: 'Takes no more for now',
        at: '2026-12-22T11:00',
      },
      detail({ answers: [], pages: [] }),
    ),
    applyJob(
      {
        id: 'already',
        stop: 'already_applied',
        title: 'API Engineer',
        company: 'Sable',
        line: 'You have applied before',
        at: '2026-12-21T11:00',
      },
      detail({ answers: [], pages: [] }),
    ),
    applyJob(
      {
        id: 'dropped',
        stop: 'not_applying',
        title: 'Systems Engineer',
        company: 'Juniper',
        line: 'You are not applying',
        at: '2026-12-20T11:00',
      },
      detail({ answers: [], pages: [] }),
    ),
  ];
}

type Asked = Omit<ApplyQuestion, 'jobs'> & { jobs: string[] };

const question = (partial: Partial<Asked> & Pick<Asked, 'id' | 'question'>): Asked => ({
  options: [],
  many: false,
  suggested: null,
  scope: 'profile',
  now: null,
  jobs: [],
  ...partial,
});

export function applyQuestions(): Asked[] {
  return [
    question({
      id: 'notice',
      question: 'What is your notice period?',
      suggested: '15 days',
      now: '30 days',
      jobs: ['q1', 'q2'],
    }),
    question({
      id: 'relocate',
      question: 'Can you move to Bengaluru?',
      options: ['Yes', 'No'],
      scope: 'company',
      jobs: ['q1'],
    }),
  ];
}

export const applyFact = (partial: Partial<ApplyFact> & Pick<ApplyFact, 'id'>): ApplyFact => ({
  name: 'Full name',
  value: 'Sam Quill',
  group: 'About you',
  company: null,
  wordings: [],
  ...partial,
});

const GROUPS = [
  'About you',
  'Address',
  'Work',
  'Education',
  'Skills',
  'Languages',
  'Pay',
  'Availability',
  'Links',
  'Permits',
  'Preferences',
  'Other',
];

/** A full profile's worth of invented facts, some of them a few sentences long. */
export const manyFacts = (count = 90): ApplyFact[] =>
  Array.from({ length: count }, (_, i) =>
    applyFact({
      id: `m${i}`,
      name: i % 9 === 4 ? `Why do you want this kind of work? (${i})` : `Detail ${i}`,
      value:
        i % 9 === 4
          ? 'I like building tools that people use every day. I learn fastest when I can talk to them. A small team where I own what I ship suits me.'
          : `Invented value ${i}`,
      group: GROUPS[i % GROUPS.length]!,
    }),
  );

export const applyWaiting = (partial: Partial<ApplyWaiting> = {}): ApplyWaiting => ({
  facts: manyFacts(),
  gaps: ['Marital status', 'Passport number'],
  conflicts: [{ name: 'Experience', values: ['1', '1.5 (used)'] }],
  limits: { maxYears: 3, places: ['India'], remote: true, graduationYear: 2025 },
  logins: 3,
  signUp: true,
  ...partial,
});

export function applyProfile(): ApplyProfile {
  return {
    facts: [
      applyFact({ id: 'f1' }),
      applyFact({ id: 'f2', name: 'Email', value: 'sam@example.com' }),
      applyFact({ id: 'f3', name: 'Notice period', value: '30 days', group: 'Work' }),
      applyFact({
        id: 'f4',
        name: 'Why this company',
        value: 'I use their tools.',
        group: 'Work',
        company: 'Fernhill',
      }),
    ],
    gaps: ['Marital status'],
    conflicts: [{ name: 'Experience', values: ['1 year', '1.5 years'] }],
    waiting: null,
    limits: { maxYears: 3, places: ['India'], remote: true, graduationYear: 2025 },
    resumes: [
      { id: 'r1', name: 'General', about: 'Most engineering jobs', usual: true },
      { id: 'r2', name: 'Frontend', about: 'Interface work', usual: false },
    ],
    logins: [
      {
        id: 'l1',
        site: 'jobs.northwind.example',
        company: 'Northwind',
        username: 'sam@example.com',
        google: false,
      },
    ],
    signUp: true,
  };
}

export type FakeApply = {
  /** Instead of the invented jobs. */
  jobs?: Job[];
  questions?: Asked[];
  profile?: Partial<ApplyProfile>;
  paused?: boolean;
  held?: string;
  missing?: ApplyList['missing'];
  /** The link to Resume is on and it could give a resume. */
  tailoring?: boolean;
  /** Rows to a page. */
  page?: number;
};

const invalid = (message: string) => ({ code: 'validation', message, details: null });
const missingJob = () => ({
  code: 'not_found',
  message: 'That job is no longer here.',
  details: null,
});

const OVER = (r: ApplyRow) => r.state === 'stopped' && !r.waits;
const IN: Record<ApplyFilter, (r: ApplyRow) => boolean> = {
  all: () => true,
  needs_you: (r) => r.waits,
  queued: (r) => r.state === 'queued',
  applied: (r) => r.state === 'applied',
  over: OVER,
};

export function fakeApply(options: FakeApply = {}) {
  let jobs = options.jobs ?? applyJobs();
  let asked = options.questions ?? (options.jobs ? [] : applyQuestions());
  const profile: ApplyProfile = { ...applyProfile(), ...options.profile };
  let paused = !!options.paused;
  let made = 0;

  const find = (id: string) => {
    const job = jobs.find((j) => j.row.id === id);
    if (!job) throw missingJob();
    return job;
  };
  const rank = (r: ApplyRow) =>
    r.state === 'running' ? 0 : r.waits ? 1 : r.state === 'queued' ? 2 : 3;
  const sorted = () => [...jobs].sort((a, b) => rank(a.row) - rank(b.row)).map((j) => j.row);
  const rowsOf = (ids: string[]) =>
    ids.flatMap((id) => jobs.filter((j) => j.row.id === id).map((j) => j.row));
  const openFor = (id: string): ApplyQuestion[] =>
    asked.filter((q) => q.jobs.includes(id)).map((q) => ({ ...q, jobs: rowsOf(q.jobs) }));

  function list(input: { filter?: ApplyFilter; before?: string | null }): ApplyList {
    const rows = sorted().filter(IN[input.filter ?? 'all']);
    const size = options.page ?? 50;
    const from = input.before ? Number(input.before) : 0;
    const count = (test: (r: ApplyRow) => boolean) => jobs.filter((j) => test(j.row)).length;
    return {
      needsYou: count(IN.needs_you),
      queued: count(IN.queued),
      running: count((r) => r.state === 'running'),
      applied: count(IN.applied),
      appliedThisWeek: count(IN.applied),
      questions: asked.length,
      paused,
      held: options.held ?? null,
      missing: options.missing ?? [],
      tailoring: !!options.tailoring,
      rows: rows.slice(from, from + size),
      next: rows.length > from + size ? String(from + size) : null,
    };
  }

  function query(name: string, input: unknown): unknown {
    const q = (input ?? {}) as { id: string; page: number };
    if (name === 'list') return list(q as never);
    if (name === 'profile') return profile;
    if (name === 'questions')
      return { questions: asked.map((x) => ({ ...x, jobs: rowsOf(x.jobs) })) };
    if (name === 'picture') return { data: PICTURE };
    const job = find(q.id);
    const rivals =
      job.row.stop === 'pick'
        ? jobs
            .filter((j) => j.row.stop === 'pick' && j.row.company === job.row.company)
            .map((j) => j.row)
            .filter((r) => r.id !== job.row.id)
        : [];
    return { ...detail(), ...job.detail, row: job.row, open: openFor(q.id), rivals };
  }

  function move(id: string, to: Partial<ApplyRow>) {
    const job = find(id);
    job.row = applyRow({ ...job.row, ...to });
  }
  const queue = (id: string) => move(id, { state: 'queued', stop: null, line: 'Waiting its turn' });
  const named = (id: string) => find(id).row.company || find(id).row.site;

  let history = 0;
  function act(name: string, input: unknown) {
    const i = (input ?? {}) as Record<string, never> & {
      id: string;
      links: string;
      answers: ApplyGiven[];
      keep: string[];
      company: string;
      text: string;
    };
    const done = (message: string, undo?: () => void) => ({
      message,
      token: `a${++history}`,
      undo,
    });
    const reversible = (message: string, change: () => void) => {
      const before = structuredClone({ jobs, profile });
      change();
      return done(message, () => {
        jobs = before.jobs;
        Object.assign(profile, before.profile);
      });
    };
    switch (name) {
      case 'add': {
        const links = i.links.match(/https?:\/\/[^\s<>"']+/g) ?? [];
        if (!links.length) throw invalid('There is no link in that.');
        for (const link of links) {
          jobs.push(
            applyJob(
              { id: `new${++made}`, title: '', company: '', site: new URL(link).host },
              detail({ link, answers: [], pages: [], steps: [], consents: [], description: '' }),
            ),
          );
        }
        return done(links.length === 1 ? 'Added 1 job.' : `Added ${links.length} jobs.`);
      }
      case 'answer': {
        const ids = i.answers.map((a) => a.id);
        const touched = asked.filter((q) => ids.includes(q.id)).flatMap((q) => q.jobs);
        asked = asked.filter((q) => !ids.includes(q.id));
        for (const id of touched) if (!asked.some((q) => q.jobs.includes(id))) queue(id);
        return done('Answers sent.');
      }
      case 'tell':
        queue(i.id);
        return done('It will try again with that.');
      case 'try_again':
        queue(i.id);
        return done(`${named(i.id)} is queued again.`);
      case 'apply_anyway':
        queue(i.id);
        return done(`${named(i.id)} is queued.`);
      case 'send':
        queue(i.id);
        return done(`Sending to ${named(i.id)}.`);
      case 'mark_applied':
        return reversible('Marked applied.', () =>
          move(i.id, { state: 'applied', stop: null, line: 'Applied' }),
        );
      case 'not_applying':
        return reversible(`Not applying to ${named(i.id)}.`, () =>
          move(i.id, { state: 'stopped', stop: 'not_applying', line: 'You are not applying' }),
        );
      case 'remove': {
        const who = named(i.id);
        return reversible(`Removed ${who}.`, () => {
          jobs = jobs.filter((j) => j.row.id !== i.id);
        });
      }
      case 'resume_open':
        return { message: 'Opening the resume.', undo: null };
      case 'open_browser':
        return done('');
      case 'pick': {
        for (const j of jobs.filter((j) => j.row.stop === 'pick' && j.row.company === i.company)) {
          if (i.keep.includes(j.row.id)) queue(j.row.id);
          else move(j.row.id, { stop: 'not_applying', line: 'You picked others' });
        }
        return done(`Applying to ${i.keep.length}.`);
      }
      case 'pause':
      case 'resume':
        paused = name === 'pause';
        return done(paused ? 'Paused.' : 'Resumed.');
      case 'fact_save': {
        const fact = input as ApplyFact & { id: string | null };
        return reversible('Profile changed.', () => {
          const id = fact.id ?? `f${++made}x`;
          const next = applyFact({ ...fact, id });
          const at = profile.facts.findIndex((f) => f.id === id);
          profile.facts =
            at < 0 ? [...profile.facts, next] : profile.facts.map((f, n) => (n === at ? next : f));
          profile.gaps = profile.gaps.filter((g) => g !== fact.name);
          profile.conflicts = profile.conflicts.filter((c) => c.name !== fact.name);
        });
      }
      case 'fact_remove':
        return reversible('Removed from your profile.', () => {
          profile.facts = profile.facts.filter((f) => f.id !== i.id);
        });
      case 'limits_save':
        return reversible('Limits saved.', () => {
          profile.limits = input as ApplyLimits;
        });
      case 'resume_add': {
        const r = input as { name: string; about: string };
        if (!r.name.trim()) throw invalid('Give the resume a name.');
        const data = (input as { data: string }).data;
        if (!atob(data).startsWith('%PDF')) throw invalid('That file is not a PDF.');
        profile.resumes = [
          ...profile.resumes,
          { id: `r${++made}x`, name: r.name, about: r.about, usual: !profile.resumes.length },
        ];
        return done('Resume added.');
      }
      case 'resume_save': {
        const r = input as ApplyProfile['resumes'][number];
        profile.resumes = profile.resumes.map((x) =>
          x.id === r.id ? { ...r } : { ...x, usual: r.usual ? false : x.usual },
        );
        return done('Resume saved.');
      }
      case 'resume_remove':
        profile.resumes = profile.resumes.filter((r) => r.id !== i.id);
        return done('Resume removed.');
      case 'login_remove':
        profile.logins = profile.logins.filter((l) => l.id !== i.id);
        return done('Sign-in removed.');
      case 'import':
        if (!i.text.trim().startsWith('{')) throw invalid('That file is not a profile.');
        profile.waiting = applyWaiting();
        return done('Imported. Check it before it is used.');
      case 'import_accept': {
        const { facts, gaps, conflicts, limits, signUp } = profile.waiting!;
        Object.assign(profile, { facts, gaps, conflicts, limits, signUp, waiting: null });
        return done('Your profile was replaced.');
      }
      case 'import_drop':
        profile.waiting = null;
        return done('The import was discarded.');
      default:
        throw { code: 'not_found', message: `No action ${name}.`, details: null };
    }
  }

  function waiting() {
    const items = sorted().filter((r) => r.waits && r.stop !== 'questions');
    const words: Partial<Record<ApplyStop, string>> = {
      review: 'Review',
      captcha: 'Open',
      code: 'Open',
      unclear: 'Check',
      pick: 'Pick',
    };
    return [
      ...(asked.length
        ? [
            {
              item: { module: 'apply', id: 'questions' },
              title: asked.length === 1 ? '1 question' : `${asked.length} questions`,
              subtitle: 'Jobs are waiting for your answers',
              since: '1 h',
              action: 'Answer',
              quickAct: null,
            },
          ]
        : []),
      ...items.map((r) => ({
        item: { module: 'apply', id: r.id },
        title: r.title ? `${r.title} at ${r.company}` : r.site,
        subtitle: r.line,
        since: '1 h',
        action: words[r.stop!] ?? 'Look',
        quickAct: null,
      })),
    ];
  }

  return {
    query,
    act,
    waiting,
    figure: () => ({
      value: String(jobs.filter((j) => j.row.state === 'applied').length),
      unit: 'applied this week',
      detail: null,
      bar: null,
      link: null,
    }),
    get jobs() {
      return jobs;
    },
    get profile() {
      return profile;
    },
    move,
  };
}
