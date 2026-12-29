/** The fake engine's Auto Apply, with invented jobs: every state and every reason to stop. */
import type {
  ApplyAnswer,
  ApplyAsks,
  ApplyAttempt,
  ApplyColumn,
  ApplyCosts,
  ApplyCostsPeriod,
  ApplyDoing,
  ApplyFact,
  ApplyGiven,
  ApplyHeard,
  ApplyJob,
  ApplyLimits,
  ApplyList,
  ApplyListInput,
  ApplyLive,
  ApplyMail,
  ApplyProfile,
  ApplyQuestion,
  ApplyRow,
  ApplyStage,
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

/** An invented resume's page, as Resume draws it. */
export const DRAWING = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 210 297"></svg>';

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

type RowParts = Partial<ApplyRow> & Pick<ApplyRow, 'id'>;

const stageOf = (r: Pick<ApplyRow, 'state' | 'stop' | 'waits' | 'again' | 'heard'>): ApplyStage => {
  if (r.again || r.state === 'ready') return 'ready';
  if (r.state === 'queued' || r.state === 'running') return 'queued';
  // What the mails ask for waits; a no is over.
  if (r.state === 'applied')
    return r.heard === 'rejected' ? 'over' : r.waits ? 'needs_you' : 'applied';
  return r.waits ? 'needs_you' : 'over';
};

export const applyRow = (partial: RowParts): ApplyRow => {
  const stop = partial.stop ?? null;
  const row: ApplyRow = {
    title: 'Software Engineer',
    company: 'Northwind',
    place: 'Pune',
    site: 'jobs.northwind.example',
    state: stop ? 'stopped' : 'queued',
    stop,
    waits: !!stop && WAITS.includes(stop),
    stage: 'queued',
    group: '',
    line: 'Waiting its turn',
    number: '482',
    tail: '482',
    added: '2026-12-26T09:00',
    at: '2026-12-26T09:42',
    applied: null,
    again: false,
    review: false,
    tailor: false,
    resume: null,
    pay: null,
    experience: null,
    fit: null,
    attempts: 0,
    seconds: null,
    usd: null,
    heard: null,
    quiet: false,
    probable: false,
    ...partial,
  };
  return { ...row, stage: stageOf(row) };
};

export const applyJob = (partial: Parameters<typeof applyRow>[0], detail: Detail = {}): Job => ({
  row: applyRow(partial),
  detail,
});

export const applyAnswer = (partial: Partial<ApplyAnswer> = {}): ApplyAnswer => ({
  consent: false,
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

export const applyDoing = (partial: Partial<ApplyDoing> = {}): ApplyDoing => ({
  at: '2026-12-26T09:40',
  seconds: 12,
  text: 'Filled First name, Email and 4 more',
  kind: 'filled',
  given: [{ question: 'Full name', value: 'Sam Quill' }],
  ...partial,
});

export const applyAttempt = (partial: Partial<ApplyAttempt> = {}): ApplyAttempt => ({
  number: 1,
  at: '2026-12-26T09:40',
  seconds: 142,
  usd: 0.12,
  state: 'stopped',
  stop: 'review',
  line: 'Filled two pages and waited.',
  byUser: false,
  pages: [
    {
      number: 1,
      title: 'About you',
      site: 'jobs.northwind.example',
      at: '2026-12-26T09:40',
      before: true,
      after: true,
      doing: [applyDoing()],
      answers: ANSWERS.slice(0, 2),
    },
    {
      number: 2,
      title: 'Questions',
      site: 'jobs.northwind.example',
      at: '2026-12-26T09:41',
      before: true,
      after: true,
      doing: [applyDoing({ seconds: 80, text: 'Chose India', given: [] })],
      answers: [
        ...ANSWERS.slice(2),
        applyAnswer({
          id: 'an5',
          question: 'I agree to the processing of my data for this application.',
          value: 'Yes',
          consent: true,
          page: 2,
        }),
      ],
    },
  ],
  ...partial,
});

const detail = (extra: Detail = {}): Detail => ({
  costs: [],
  link: 'https://jobs.northwind.example/roles/482',
  addedAt: '2026-12-26T09:00',
  appliedAt: null,
  review: false,
  resume: 'General',
  resumeWhy: null,
  resumeFile: true,
  resumeDrawing: false,
  rule: null,
  confirmation: null,
  reference: null,
  route: [
    { site: 'linkedin.example', address: 'https://www.linkedin.example/jobs/482' },
    { site: 'jobs.northwind.example', address: 'https://jobs.northwind.example/roles/482' },
  ],
  timeline: [
    { at: '2026-12-26T09:00', text: 'You added it' },
    { at: '2026-12-26T09:40', text: 'Started' },
  ],
  posting: {
    site: 'jobs.northwind.example',
    summary: DESCRIPTION,
    duties: ['Build tools for the warehouse teams'],
    must: ['Two years of TypeScript'],
    nice: ['Some Rust'],
    skills: ['TypeScript'],
    company: 'Northwind ships parts.',
    differences: ['LinkedIn says three years.'],
    original: 'We are looking for an engineer.',
  },
  facts: [
    { name: 'pay', value: '18 to 22 lakh', quote: 'CTC 18-22 LPA' },
    { name: 'experience', value: '2 years', quote: '2+ years' },
  ],
  watch: [{ name: 'bond', value: '12 months', quote: 'A one year bond applies.' }],
  fit: [{ need: 'TypeScript', how: 'met', why: 'Two projects use it.' }],
  told: [{ question: 'Notice period', value: '30 days' }],
  others: 0,
  attempts: [applyAttempt()],
  messages: [],
  reading: false,
  same: false,
  pageOpen: true,
  mails: [],
  probable: null,
  asking: null,
  follows: false,
  ...extra,
});

/** A job with nothing read or tried yet. */
const unread: Detail = {
  attempts: [],
  posting: null,
  facts: [],
  watch: [],
  fit: [],
  told: [],
  route: [],
  timeline: [],
};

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
      detail({
        attempts: [applyAttempt({ state: 'running', stop: null, line: 'Filling page 2' })],
      }),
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
      detail({ attempts: [] }),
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
        attempts: [applyAttempt({ stop: 'stuck', line: 'The date field refused the date' })],
      }),
    ),
    applyJob(
      { id: 'pick1', stop: 'pick', title: 'QA Engineer', company: 'Orchard', line: 'Pick which' },
      detail({ attempts: [] }),
    ),
    applyJob(
      {
        id: 'pick2',
        stop: 'pick',
        title: 'Mobile Engineer',
        company: 'Orchard',
        line: 'Pick which',
      },
      detail({ attempts: [] }),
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
      detail({ ...unread, pageOpen: false }),
    ),
    applyJob(
      {
        id: 'ready',
        state: 'ready',
        title: '',
        company: '',
        place: '',
        site: 'careers.alder.example',
        number: '9001',
        line: 'Not started',
      },
      detail({ ...unread, pageOpen: false }),
    ),
    applyJob(
      {
        id: 'halted',
        state: 'ready',
        again: true,
        title: 'QA Lead',
        company: 'Bramble',
        line: 'You stopped it on page 2, nothing sent',
      },
      detail(),
    ),
    applyJob(
      { id: 'queued', title: '', company: '', place: '', site: 'boards.example.org' },
      detail({ ...unread, pageOpen: false }),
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
      detail({ attempts: [] }),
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
      detail({ attempts: [], rule: 'You have at least 8 years of experience.' }),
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
      detail({ attempts: [] }),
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
      detail({ attempts: [] }),
    ),
    applyJob(
      {
        id: 'twin',
        stop: 'already_applied',
        title: 'Search Engineer',
        company: 'Sable',
        line: 'Same as API Engineer at Sable. Apply anyway may send a second application',
        at: '2026-12-21T10:00',
      },
      detail({ attempts: [], same: true }),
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
      detail({ attempts: [] }),
    ),
  ];
}

/* ---------- mails that found their job ---------- */

export const applyMail = (partial: Partial<ApplyMail> & Pick<ApplyMail, 'id'>): ApplyMail => ({
  thread: `t-${partial.id}`,
  mail: `mm-${partial.id}`,
  sender: 'Fabrikam Careers',
  subject: 'Your application',
  at: '2026-12-25T11:00',
  sentence: 'Thank you, we have received your application.',
  kind: 'received',
  asks: null,
  by: null,
  ...partial,
});

const SHORT = new Intl.DateTimeFormat('en-GB', {
  weekday: 'short',
  day: 'numeric',
  month: 'short',
  timeZone: 'UTC',
});
/** "Wed 30 Dec", as the engine writes a day. */
const dayWords = (date: string) => SHORT.format(new Date(`${date}T00:00:00Z`)).replace(',', '');

/** The newest mail decides, but a receipt never takes back what came after it. */
const deciding = (mails: ApplyMail[]) =>
  mails.find((m) => m.kind && m.kind !== 'received') ?? mails.find((m) => m.kind === 'received');

const asksOf = (kind: ApplyHeard | null | undefined) => kind === 'asks' || kind === 'offer';

function lineOf(mail: ApplyMail, appliedAt: string): string {
  const quote = `“${mail.sentence}”`;
  if (asksOf(mail.kind))
    return mail.asks ? `${mail.asks}${mail.by ? ` by ${dayWords(mail.by)}` : ''}` : quote;
  if (mail.kind !== 'rejected') return quote;
  const days = Math.round(
    (Date.parse(mail.at.slice(0, 10)) - Date.parse(appliedAt.slice(0, 10))) / 86_400_000,
  );
  return `Rejected after ${days === 1 ? '1 day' : `${days} days`}: ${quote}`;
}

/** An applied job as its mails leave it. */
function settle(job: Job): Job {
  const mails = [...(job.detail.mails ?? [])].sort((a, b) => b.at.localeCompare(a.at));
  const mail = deciding(mails);
  const { waits: _, ...rest } = job.row;
  const probable = job.detail.probable;
  const asking = mail && asksOf(mail.kind) ? mail : null;
  const suggests = !!probable && asksOf(probable.mail.kind);
  job.detail = { ...job.detail, mails, asking, follows: true };
  job.row = applyRow({
    ...rest,
    heard: mail?.kind ?? null,
    probable: !!probable,
    waits: !!asking || suggests,
    quiet: false,
    ...(mail ? { line: lineOf(mail, job.row.applied ?? job.row.at) } : {}),
    ...(probable && !mail
      ? {
          line: suggests
            ? `Probably for this job: ${lineOf(probable.mail, job.row.at)}`
            : 'A mail from them is probably about this job',
        }
      : {}),
  });
  return job;
}

const SENT = 'Thank you. We have received your application.';

function sentJob(
  id: string,
  title: string,
  company: string,
  applied: string,
  extra: Detail = {},
): Job {
  return applyJob(
    { id, title, company, state: 'applied', at: applied, applied, line: SENT },
    detail({ appliedAt: applied, confirmation: SENT, reference: null, follows: true, ...extra }),
  );
}

/** One applied job for every thing its mails can say, all invented. */
export function mailJobs(): Job[] {
  const receipt = (id: string, sender: string, at: string) =>
    applyMail({ id: `${id}-got`, sender, at, subject: 'We have your application' });
  const heard = (
    id: string,
    title: string,
    company: string,
    mail: Partial<ApplyMail>,
    applied = '2026-12-23T10:00',
  ) => {
    const sender = `${company} Careers`;
    const first = receipt(id, sender, applied.replace('T10:00', 'T10:05'));
    const next = applyMail({ id: `${id}-next`, sender, at: '2026-12-25T11:00', ...mail });
    return settle(sentJob(id, title, company, applied, { mails: [next, first] }));
  };
  const maybe = (
    id: string,
    title: string,
    company: string,
    others: string[],
    mail: Partial<ApplyMail>,
    why: string,
  ) => {
    const rows = others.map((other, i) =>
      sentJob(`${id}-${i}`, other, company, '2026-12-22T10:00'),
    );
    const suggested = applyMail({
      id: `${id}-mail`,
      sender: `${company} Careers`,
      at: '2026-12-26T09:05',
      ...mail,
    });
    const job = settle(
      sentJob(id, title, company, '2026-12-22T11:00', {
        probable: { mail: suggested, why, others: rows.map((r) => r.row) },
      }),
    );
    return [job, ...rows];
  };
  return [
    heard('asks', 'Web Engineer', 'Fabrikam', {
      subject: 'A next step for Web Engineer',
      sentence: 'Please complete the coding test by Wed 30 Dec.',
      kind: 'asks',
      asks: 'Take the test',
      by: '2026-12-30',
    }),
    heard('offer', 'Software Engineer', 'Coho Winery', {
      subject: 'Our offer',
      sentence: 'We are glad to offer you the role.',
      kind: 'offer',
      asks: 'Answer their offer',
      by: '2026-12-31',
    }),
    heard('interview', 'UI Engineer', 'Northwind', {
      subject: 'Interview for UI Engineer',
      sentence: 'We would like to talk with you on Tue 29 Dec at 15:00.',
      kind: 'interview',
    }),
    heard('rejected', 'Mobile Engineer', 'Tailspin', {
      subject: 'Your application for Mobile Engineer',
      sentence: 'We will not be moving forward with your application.',
      kind: 'rejected',
    }),
    settle(
      sentJob('received', 'Data Engineer', 'Adatum', '2026-12-24T10:00', {
        mails: [
          applyMail({
            id: 'received-got',
            sender: 'Adatum Careers',
            sentence: 'Your application is with our team.',
          }),
        ],
      }),
    ),
    applyJob(
      {
        id: 'quiet',
        title: 'Product Engineer',
        company: 'Wide World Importers',
        state: 'applied',
        at: '2026-11-25T11:20',
        applied: '2026-11-25T11:20',
        line: 'No reply in 31 days',
        quiet: true,
      },
      detail({ appliedAt: '2026-11-25T11:20', confirmation: SENT, follows: true }),
    ),
    ...maybe(
      'maybe',
      'Frontend Engineer',
      'Graphic Design Institute',
      ['Design Engineer', 'Web Developer'],
      {
        subject: 'About your application',
        sentence: 'We have decided not to take your application further.',
        kind: 'rejected',
      },
      'The mail names no job. Of your 3 applications there, only this one has had no answer.',
    ),
    ...maybe(
      'call',
      'Backend Engineer',
      'Southridge Video',
      ['Platform Engineer'],
      {
        subject: 'Choose a time to talk',
        sentence: 'Please choose a time for a first call by Tue 29 Dec.',
        kind: 'asks',
        asks: 'Choose a time for a call',
        by: '2026-12-29',
      },
      'The mail names no job, and you sent 2 applications there on one day.',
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
  /** Instead of what the running job is doing. */
  live?: Partial<ApplyLive>;
  /** A message stays unread until `read` is called. */
  slow?: boolean;
  /** What applications cost; nothing unless said, and null when it cannot be read. */
  costs?: Partial<Record<ApplyCostsPeriod, ApplyCosts>> | null;
};

/** The few words that are plainly a yes: the engine's own list. */
const YES = ['yes', 'yes please', 'yes, apply again', 'do it', 'go ahead', 'ok', 'sure'];

const invalid = (message: string) => ({ code: 'validation', message, details: null });
const missingJob = () => ({
  code: 'not_found',
  message: 'That job is no longer here.',
  details: null,
});

const TODAY = '2026-12-26';
const dayOf = (at: string) => at.slice(0, 10);
const addDays = (date: string, n: number) =>
  new Date(Date.parse(`${date}T00:00:00Z`) + n * 86_400_000).toISOString().slice(0, 10);
const ORDER: ApplyStage[] = ['needs_you', 'ready', 'queued', 'applied', 'over'];

const fieldOf = (r: ApplyRow, column: ApplyColumn): string => {
  if (column === 'job') return r.company;
  if (column === 'state') return r.again ? 'stopped_by_you' : (r.stop ?? r.heard ?? r.state);
  if (column === 'place') return r.place;
  if (column === 'site') return r.site;
  if (column === 'line') return r.line;
  if (column === 'added') return r.added;
  if (column === 'applied') return r.applied ?? '';
  if (column === 'updated') return r.at;
  return String((r as unknown as Record<string, unknown>)[column] ?? '');
};

function passes(
  r: ApplyRow,
  input: ApplyListInput,
  but: { stage?: boolean; day?: boolean; column?: ApplyColumn } = {},
) {
  if (!but.stage && input.stage && r.stage !== input.stage) return false;
  if (
    !but.day &&
    input.day &&
    dayOf(input.stage === 'applied' ? (r.applied ?? '') : r.at) !== input.day
  )
    return false;
  const words = (input.search ?? '').toLowerCase();
  if (
    words &&
    !`${r.title} ${r.company} ${r.place} ${r.site} ${r.number}`.toLowerCase().includes(words)
  )
    return false;
  return (input.filters ?? []).every((f) => {
    if (f.column === but.column) return true;
    const value = fieldOf(r, f.column);
    if (f.values?.length && !f.values.includes(value)) return false;
    if (f.from && dayOf(value) < f.from) return false;
    if (f.to && dayOf(value) > f.to) return false;
    return !f.text || value.toLowerCase().includes(f.text.toLowerCase());
  });
}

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
  const sorted = () => jobs.map((j) => j.row);
  const rowsOf = (ids: string[]) =>
    ids.flatMap((id) => jobs.filter((j) => j.row.id === id).map((j) => j.row));
  const openFor = (id: string): ApplyQuestion[] =>
    asked.filter((q) => q.jobs.includes(id)).map((q) => ({ ...q, jobs: rowsOf(q.jobs) }));

  function list(input: ApplyListInput): ApplyList {
    const all = sorted();
    const found = all.filter((r) => passes(r, input));
    const grouping = input.group ?? 'stage';
    const keyOf = (r: ApplyRow) =>
      grouping === 'none' ? '' : grouping === 'date' ? dayOf(r.at) : r.stage;
    const ids = [...new Set(found.map(keyOf))].sort((a, b) =>
      grouping === 'stage'
        ? ORDER.indexOf(a as ApplyStage) - ORDER.indexOf(b as ApplyStage)
        : b.localeCompare(a),
    );
    const groups = ids.map((id) => ({ id, count: found.filter((r) => keyOf(r) === id).length }));
    const ordered = ids.flatMap((id) => {
      if (input.folded?.includes(id)) return [];
      const rows = found.filter((r) => keyOf(r) === id);
      const by = input.sort?.by;
      if (by)
        rows.sort(
          (a, b) => fieldOf(a, by).localeCompare(fieldOf(b, by)) * (input.sort!.down ? -1 : 1),
        );
      return rows.map((r) => ({ ...r, group: id }));
    });
    const size = options.page ?? 50;
    const from = input.before ? Number(input.before) : 0;
    const count = (stage: ApplyStage) => all.filter((r) => r.stage === stage).length;
    const week = input.week ?? TODAY;
    const monday = addDays(week, -((new Date(`${week}T00:00:00Z`).getUTCDay() + 6) % 7));
    const running = all.find((r) => r.state === 'running');
    return {
      today: TODAY,
      stages: {
        startable: all.filter((r) => r.state === 'ready' && !r.again).length,
        ready: count('ready'),
        queued: count('queued'),
        needsYou: count('needs_you'),
        applied: count('applied'),
        over: count('over'),
      },
      week: {
        days: Array.from({ length: 7 }, (_, i) => {
          const date = addDays(monday, i);
          return {
            date,
            count: all.filter((r) => passes(r, { ...input, day: date })).length,
          };
        }),
        earlier: true,
        later: addDays(monday, 7) <= TODAY,
      },
      now: running
        ? {
            id: running.id,
            title: running.title,
            company: running.company,
            site: running.site,
            seconds: 42,
            line: running.line,
          }
        : null,
      appliedThisWeek: count('applied'),
      questions: asked.length,
      paused,
      held: options.held ?? null,
      missing: options.missing ?? [],
      tailoring: !!options.tailoring,
      matched: found.length,
      groups,
      rows: ordered.slice(from, from + size),
      next: ordered.length > from + size ? String(from + size) : null,
    };
  }

  function choices(column: ApplyColumn, input: ApplyListInput) {
    const counts = new Map<string, number>();
    for (const r of sorted().filter((x) => passes(x, input, { column }))) {
      const value = fieldOf(r, column);
      counts.set(value, (counts.get(value) ?? 0) + 1);
    }
    return { choices: [...counts].map(([value, count]) => ({ value, count })) };
  }

  const pictureNumber = 1;
  function live(): ApplyLive {
    const running = sorted().find((r) => r.state === 'running') ?? null;
    return {
      job: running ? { ...running, usd: 0.04 } : null,
      seconds: 42,
      words: running ? 'The second page asks where you live.' : null,
      doing: running
        ? [applyDoing(), applyDoing({ seconds: 30, text: 'Chose India', given: [] })]
        : [],
      page: running ? { number: 2, title: 'Questions', site: running.site } : null,
      picture: running ? pictureNumber : 0,
      clicked: false,
      queued: sorted().filter((r) => r.state === 'queued').length,
      paused,
      ended: null,
      usd: running ? 0.12 : null,
      busy: null,
      resumeDrawing: false,
      ...options.live,
    };
  }

  function query(name: string, input: unknown): unknown {
    const q = (input ?? {}) as { id: string; page: number; text: string };
    if (name === 'list') return list(q as never);
    if (name === 'choices') {
      const asked_ = input as { column: ApplyColumn; list: ApplyListInput };
      return choices(asked_.column, asked_.list);
    }
    if (name === 'check') {
      const seen = new Set<string>();
      const lines = q.text.split('\n').filter((l) => l.trim());
      return {
        lines: lines.map((line) => {
          const link = line.match(/https?:\/\/[^\s<>"']+/)?.[0];
          const old = jobs.find((j) => j.detail.link === link && j.row.id === 'done');
          const kind = !link ? 'not_a_link' : old ? 'here' : seen.has(link) ? 'twice' : 'new';
          if (link) seen.add(link);
          return { text: link ?? line, kind, job: old?.row ?? null };
        }),
      };
    }
    if (name === 'costs') {
      const { period } = input as { period: ApplyCostsPeriod };
      if (options.costs === null) throw invalid('Could not read what applications cost.');
      return options.costs?.[period] ?? { sent: 0, sentUsd: 0, unsent: 0, unsentUsd: 0 };
    }
    if (name === 'live') return live();
    if (name === 'live_picture') return { picture: pictureNumber, data: PICTURE };
    if (name === 'profile') return profile;
    if (name === 'questions')
      return { questions: asked.map((x) => ({ ...x, jobs: rowsOf(x.jobs) })) };
    if (name === 'picture') return { data: PICTURE };
    if (name === 'resume_drawing') return { svg: DRAWING };
    const job = find(q.id);
    const rivals =
      job.row.stop === 'pick'
        ? jobs
            .filter((j) => j.row.stop === 'pick' && j.row.company === job.row.company)
            .map((j) => j.row)
            .filter((r) => r.id !== job.row.id)
        : [];
    const whole = { ...detail(), ...job.detail, row: job.row, open: openFor(q.id), rivals };
    // A question can be answered only while it is the last thing said.
    const said = whole.messages ?? [];
    const messages = said.map((m, i) => (i === said.length - 1 ? m : { ...m, asks: null }));
    // The other jobs a mail could be about, as they stand now.
    const probable = whole.probable && {
      ...whole.probable,
      others: rowsOf(whole.probable.others.map((r) => r.id)),
    };
    return { ...whole, messages, probable };
  }

  function move(id: string, to: Partial<ApplyRow>) {
    const job = find(id);
    const waits = 'stop' in to ? undefined : job.row.waits;
    const { waits: _, ...rest } = job.row;
    job.row = applyRow({ ...rest, ...(waits === undefined ? {} : { waits }), ...to });
  }
  const queue = (id: string) =>
    move(id, { state: 'queued', stop: null, waits: false, again: false, line: 'Waiting its turn' });
  const named = (id: string) => find(id).row.company || find(id).row.site;

  function message(id: string, you: boolean, text: string, asks: ApplyAsks | null = null) {
    const job = find(id);
    const messages = [...(job.detail.messages ?? []), { at: `${TODAY}T09:45`, you, text, asks }];
    job.detail = { ...job.detail, messages };
  }

  /** What the engine would make of the newest message, in code's own words. */
  function read(id: string) {
    const job = find(id);
    const said = job.detail.messages ?? [];
    const last = said.at(-1);
    if (!last?.you) return;
    const t = last.text.toLowerCase().trim();
    const asked = said.at(-2)?.asks === 'apply_again';
    const row = job.row;
    const running = row.state === 'running';
    const clicked = row.state === 'applied' || row.stop === 'unclear';
    const answer = (text: string, asks: ApplyAsks | null = null) => message(id, false, text, asks);
    const front = () => {
      queue(id);
      const moved = find(id);
      jobs = [moved, ...jobs.filter((j) => j !== moved)];
    };
    const twice = () => {
      front();
      answer('Applying a second time, as you asked. It is first in the queue.');
    };
    const change = (to: Partial<ApplyRow>, then: string) => {
      if (clicked) return answer('It has been sent already.');
      move(id, to);
      if (to.review !== undefined) find(id).detail.review = to.review;
      answer(running ? 'That counts from its next try.' : then);
    };
    job.detail = { ...job.detail, reading: false };

    if (asked && YES.includes(t.replace(/[.!]+$/, ''))) return twice();
    if (asked && /^no\b/.test(t)) return answer('Left as it is.');
    if (/\bmark\b.*\bsent\b|\bi sent it\b|it went through/.test(t)) {
      if (row.state === 'applied') return answer('It is marked as sent already.');
      move(id, { state: 'applied', stop: null, waits: false, line: 'Applied' });
      return answer('Marked as sent, on your word.');
    }
    if (/before you submit|ask me/.test(t))
      return change({ review: true }, 'It will wait for you before it sends.');
    if (/general resume/.test(t)) {
      const usual = profile.resumes.find((r) => r.usual);
      return change(
        { resume: usual?.id ?? null, tailor: false },
        'It will send your usual resume.',
      );
    }
    if (/^stop\b/.test(t)) {
      if (!running && row.state !== 'queued') return answer('It is not running.');
      move(id, { state: 'ready', again: !!running, stop: null, line: 'You stopped it' });
      return answer('Stopped.');
    }
    const plain = !/\?|\bnot\b|don.t|\bnever\b|\bno\b/.test(t);
    if (plain && /\bapply (it )?again\b/.test(t) && clicked) return twice();
    if (/apply|redo|try|click|link|date|type|use|go on|go ahead|notice|start/.test(t)) {
      if (row.state === 'applied')
        return answer('It has been sent already. Should I apply a second time?', 'apply_again');
      if (clicked)
        return answer(
          'It may have gone through already. Should I apply a second time?',
          'apply_again',
        );
      if (running) return answer('Got it. I will take that into account before the next step.');
      const busy = jobs.some((j) => j.row.state === 'running');
      front();
      return answer(
        paused
          ? 'The queue is paused.'
          : busy
            ? 'It is first in the queue, after the job running now.'
            : 'It is first in the queue, with that.',
      );
    }
    if (t.endsWith('?')) return answer(`${row.line}.`);
    answer('I am not sure what you want done. What should I do with this job?');
  }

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
      case 'start': {
        const ids = (input as { ids: string[] }).ids;
        const chosen = jobs.filter((j) =>
          ids.length ? ids.includes(j.row.id) : j.row.state === 'ready' && !j.row.again,
        );
        for (const j of chosen)
          move(j.row.id, { state: 'queued', again: false, line: 'Waiting its turn' });
        return done(chosen.length === 1 ? 'Queued.' : `${chosen.length} jobs queued.`);
      }
      case 'reorder': {
        const { id, before, after, first } = input as {
          id: string;
          before: string | null;
          after: string | null;
          first: boolean;
        };
        const moved = find(id);
        jobs = jobs.filter((j) => j !== moved);
        const found = (other: string) => jobs.findIndex((j) => j.row.id === other);
        const at = first ? 0 : after ? found(after) + 1 : before ? found(before) : jobs.length;
        jobs.splice(at, 0, moved);
        return done('');
      }
      case 'change': {
        const c = input as { id: string; review: boolean; tailor: boolean; resume: string | null };
        move(c.id, { review: c.review, tailor: c.tailor, resume: c.resume });
        find(c.id).detail = { ...find(c.id).detail, review: c.review };
        return done('');
      }
      case 'stop':
        move(i.id, {
          state: 'ready',
          again: true,
          stop: null,
          line: 'You stopped it, nothing sent',
        });
        return done('Stopped.');
      case 'company_save':
        move(i.id, { company: i.company });
        return done('Company name corrected.');
      case 'add': {
        const links = i.links.match(/https?:\/\/[^\s<>"']+/g) ?? [];
        if (!links.length) throw invalid('There is no link in that.');
        for (const link of links) {
          const started = (input as { start: boolean }).start;
          jobs.push(
            applyJob(
              {
                id: `new${++made}`,
                state: started ? 'queued' : 'ready',
                title: '',
                company: '',
                site: new URL(link).host,
              },
              detail({ ...unread, link }),
            ),
          );
        }
        return done(links.length === 1 ? 'Added 1 link.' : `Added ${links.length} links.`);
      }
      case 'answer': {
        const ids = i.answers.map((a) => a.id);
        const touched = asked.filter((q) => ids.includes(q.id)).flatMap((q) => q.jobs);
        asked = asked.filter((q) => !ids.includes(q.id));
        for (const id of touched) if (!asked.some((q) => q.jobs.includes(id))) queue(id);
        return done('Answers sent.');
      }
      case 'tell':
        message(i.id, true, i.text);
        find(i.id).detail.reading = true;
        if (!options.slow) read(i.id);
        return done('Sent.');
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
      case 'mail_yes':
      case 'mail_other': {
        const from = jobs.find((j) => j.detail.probable?.mail.id === i.id);
        if (!from) throw invalid('That mail is not waiting any more.');
        const target = name === 'mail_yes' ? from.row.id : (input as { job: string | null }).job;
        const suggested = from.detail.probable!.mail;
        if (target === null)
          return reversible('Left the mail alone.', () => {
            const job = find(from.row.id);
            job.detail = { ...job.detail, probable: null };
            move(from.row.id, { probable: false, waits: false, line: SENT });
          });
        const state: Record<ApplyHeard, string> = {
          received: 'Received',
          asks: 'Asks you',
          interview: 'Interview',
          offer: 'Asks you',
          rejected: 'Rejected',
        };
        return reversible(
          `Placed with ${find(target).row.title}. It reads ${state[suggested.kind!]}.`,
          () => {
            const source = find(from.row.id);
            source.detail = { ...source.detail, probable: null };
            move(from.row.id, { probable: false, waits: false, line: SENT });
            const job = find(target);
            job.detail = { ...job.detail, mails: [suggested, ...(job.detail.mails ?? [])] };
            settle(job);
          },
        );
      }
      case 'mail_done': {
        const job = jobs.find((j) => j.detail.asking?.id === i.id);
        if (!job) throw invalid('Nothing is waiting on that mail.');
        return reversible('Marked done.', () => {
          const done = find(job.row.id);
          done.detail = { ...done.detail, asking: null };
          move(done.row.id, { waits: false, line: `Done by you: ${done.row.line}` });
        });
      }
      case 'remove': {
        const who = named(i.id);
        return reversible(`Removed ${who}.`, () => {
          jobs = jobs.filter((j) => j.row.id !== i.id);
        });
      }
      case 'resume_open':
        return done('Opening the resume.');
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
      pick: 'Choose',
      captcha: 'Open page',
      code: 'Get the code',
      unclear: 'Check',
      stuck: 'Tell it',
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
        action: words[r.stop!] ?? (r.probable ? 'Check' : r.heard ? 'Open' : 'Look'),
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
    read,
    /** The agent says something of its own, as during a run. */
    say: (id: string, text: string) => message(id, false, text),
  };
}
