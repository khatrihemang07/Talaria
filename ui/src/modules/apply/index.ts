import {
  type Action,
  defineModule,
  type ItemContext,
  type ItemRead,
  type ItemView,
  type ListContext,
  type ListView,
  type Row,
} from '../../lib/modules/types';
import { SETTING } from '../../shell/setting-names';
import AddLinks from './AddLinks.svelte';
import ApplySettings from './ApplySettings.svelte';
import { type ApplyData, acts, FILTERS, load, NEW, open, QUESTIONS } from './adapter';
import { sendAnswers } from './answering';
import JobBody from './JobBody.svelte';
import { links } from './links';
import Questions from './Questions.svelte';
import { picked, pickKey, tellKey } from './stops';
import {
  type ApplyJob,
  type ApplyMissing,
  type ApplyQuestions,
  type ApplyRow,
  CONTRACT,
} from './types';
import { flagOf, jobName, STATES, STOPS, when } from './words';

const row = (r: ApplyRow): Row => {
  const flag = flagOf(r);
  return {
    id: r.id,
    title: jobName(r),
    sub: r.line,
    meta: when(r.at),
    ...(flag ? { flag } : {}),
  };
};

const questionsRow = (count: number): Row => ({
  id: QUESTIONS,
  title: count === 1 ? '1 question' : `${count} questions`,
  sub: 'Answer once, and every job that waits goes on',
});

const MISSING: Record<ApplyMissing, { text: string; label?: string; subpage?: string }> = {
  import: { text: 'A profile you brought over waits to be checked.', label: 'Check it' },
  profile: {
    text: 'Add your profile before the first job.',
    label: 'Set up profile',
    subpage: 'profile',
  },
  resume: { text: 'Add a resume before the first job.', label: 'Add a resume', subpage: 'resumes' },
  browser: { text: 'ego-browser is not ready on your Mac. Jobs wait until it is.' },
  ai: { text: 'Add a Claude connection in Settings, AI. Jobs wait until then.' },
};
const ORDER: ApplyMissing[] = ['import', 'profile', 'resume', 'browser', 'ai'];

const EMPTY: Record<string, { title: string; text: string }> = {
  needs_you: { title: 'Nothing needs you', text: 'Jobs that stop for you appear here.' },
  queued: { title: 'Nothing is queued', text: 'Add links and they wait here for their turn.' },
  applied: { title: 'Nothing applied yet', text: 'Jobs that were sent appear here.' },
  over: { title: 'Nothing is over', text: 'Closed and ruled out jobs appear here.' },
};

function list(data: ApplyData, name: string, _context?: ListContext): ListView {
  const filter = FILTERS[name] ?? 'all';
  const l = data.list;
  const view: ListView = {
    count: l ? `${l.applied} applied` : '',
    filters: Object.keys(FILTERS),
    sections: [],
    empty: EMPTY[filter] ?? {
      title: 'No jobs yet',
      text: 'Paste links to jobs you want, and Talaria applies to them.',
    },
  };
  if (filter === 'all') view.empty = { ...view.empty, action: { label: 'Add links', open: NEW } };

  const missing = ORDER.find((m) => l?.missing.includes(m));
  if (missing) {
    const { text, label, subpage } = MISSING[missing];
    view.notice = { text, ...(label ? { action: { label, settings: subpage ?? true } } : {}) };
  } else if (l?.paused) {
    view.notice = {
      text: 'Paused. Nothing is applied until you resume.',
      action: { label: 'Resume', act: acts.resume() },
    };
  } else if (l?.held) view.notice = { text: l.held };

  if (!l || data.filter !== filter) {
    view.loading = 'Reading your jobs';
    return view;
  }

  const ask = l.questions && (filter === 'all' || filter === 'needs_you');
  const needs = [
    ...(ask ? [questionsRow(l.questions)] : []),
    ...l.rows.filter((r) => r.state === 'stopped' && r.waits).map(row),
  ];
  const of = (test: (r: ApplyRow) => boolean) => l.rows.filter(test).map(row);
  const rest = of((r) => r.state === 'applied' || (r.state === 'stopped' && !r.waits));
  const restLabel = filter === 'applied' ? 'Applied' : filter === 'over' ? 'Over' : 'Earlier';
  view.sections = [
    { label: 'Running', rows: of((r) => r.state === 'running') },
    { label: 'Needs you', rows: needs },
    { label: 'Queued', rows: of((r) => r.state === 'queued') },
    { label: restLabel, rows: rest },
  ]
    .filter((s) => s.rows.length)
    .map((s) => ({ ...s, heading: s.label }));
  view.more = l.next !== null;
  return view;
}

function add(data: ApplyData, { drafts }: ItemContext): ItemView {
  const key = (name: string) => `apply:${NEW}:${name}`;
  const text = drafts.get(key('links')) ?? '';
  const count = links(text).length;
  const tailoring = !!data.list?.tailoring;
  const send: Action = {
    label: count ? `Add ${count === 1 ? '1 job' : `${count} jobs`}` : 'Add jobs',
    style: 'primary',
    main: true,
    errorField: 'apply-links',
    check: () =>
      text.trim() ? null : { field: 'apply-links', message: 'Paste at least one link.' },
    act: () => {
      const resume = drafts.get(key('resume')) || null;
      // A resume the user chose is sent as it is.
      const tailor = tailoring && !resume && !!drafts.get(key('tailor'));
      return acts.add(text, !!drafts.get(key('review')), tailor, resume);
    },
  };
  return {
    title: 'Add links',
    meta: '',
    name: 'the new links',
    body: { component: AddLinks, props: { resumes: data.profile?.resumes ?? [], tailoring } },
    drafts: [key('links'), key('review'), key('tailor'), key('resume')],
    hints: ['⌘↵ add'],
    actions: [send, { label: 'Cancel', close: true }],
  };
}

function questions(data: ApplyData, { drafts, read }: ItemContext): ItemView {
  const got = (read ?? { state: 'loading' }) as ItemRead<ApplyQuestions>;
  const open = got.value?.questions;
  const count = open?.length ?? data.list?.questions ?? 0;
  const send = open?.length ? sendAnswers(open, drafts) : null;
  return {
    title: !count ? 'Questions' : count === 1 ? '1 question' : `${count} questions`,
    meta: count ? 'Each answer is used wherever it is asked.' : '',
    name: 'the questions',
    body: { component: Questions, props: { read: got } },
    actions: send ? [send.action] : [{ label: 'Done', main: true, close: true }],
    drafts: send?.spent ?? [],
    hints: send ? ['⌘↵ send'] : [],
  };
}

const DONE: Action = { label: 'Done', main: true, close: true };

/** What can be done about a job, the main thing first. */
function actionsFor(
  job: ApplyJob,
  drafts: ItemContext['drafts'],
  onEngine: boolean,
): { actions: Action[]; drafts: string[] } {
  const { id, stop, company } = job.row;
  const again: Action = { label: 'Try again', act: () => acts.tryAgain(id) };
  const main = (action: Action): Action => ({ ...action, style: 'primary', main: true });
  const openPage: Action = {
    label: 'Open the page',
    stays: true,
    quiet: true,
    act: () => acts.openBrowser(id),
  };
  const canOpen = onEngine && job.pageOpen;
  const dropping: Action = { label: 'Not applying', act: () => acts.notApplying(id) };
  const only = (...actions: Action[]) => ({ actions, drafts: [] as string[] });

  switch (stop) {
    case null:
      return only(DONE);
    case 'questions': {
      if (!job.open.length) return only(main(again));
      const send = sendAnswers(job.open, drafts);
      return { actions: [send.action], drafts: send.spent };
    }
    case 'review':
      return only(
        main({ label: 'Send application', deliberate: true, act: () => acts.send(id) }),
        dropping,
      );
    case 'captcha':
    case 'code':
      // Only the Mac can show the page. Elsewhere there is nothing to do but wait for it.
      if (!onEngine) return only(DONE);
      return canOpen ? only(main(openPage), again) : only(main(again));
    case 'unclear':
      return only(
        main({ label: 'It went through', act: () => acts.markApplied(id) }),
        again,
        ...(canOpen ? [openPage] : []),
      );
    case 'stuck': {
      const key = tellKey(id);
      const text = drafts.get(key) ?? '';
      const tell: Action = main({
        label: 'Tell the agent',
        errorField: key,
        check: () =>
          text.trim() ? null : { field: key, message: 'Say what it should do differently.' },
        act: () => acts.tell(id, text.trim()),
      });
      return { actions: [tell, again, ...(canOpen ? [openPage] : [])], drafts: [key] };
    }
    case 'pick': {
      const keep = picked(drafts.get(pickKey(id)));
      const count = keep.length;
      const pick: Action = main({
        label: count ? `Apply to ${count === 1 ? '1 job' : `${count} jobs`}` : 'Apply to these',
        errorField: 'apply-pick',
        check: () => (count ? null : { field: 'apply-pick', message: 'Pick at least one.' }),
        act: () => acts.pick(company, keep),
      });
      return { actions: [pick], drafts: [pickKey(id)] };
    }
    case 'trouble':
      return only(main(again), dropping);
    case 'not_eligible':
      return only(
        main({ label: 'Apply anyway', deliberate: true, act: () => acts.applyAnyway(id) }),
        DONE_PLAIN,
      );
    case 'company_limit':
      return only(DONE, again);
    case 'not_applying':
      return only(main({ ...again, label: 'Apply after all' }), DONE_PLAIN);
    default:
      return only(DONE);
  }
}
const DONE_PLAIN: Action = { label: 'Done', close: true };

function jobItem(data: ApplyData, id: string, context: ItemContext): ItemView {
  const got = (context.read ?? { state: 'loading' }) as ItemRead<ApplyJob>;
  const job = got.state === 'missing' ? undefined : got.value;
  const summary = job?.row ?? data.list?.rows.find((r) => r.id === id);
  // Where it stands is said first in the body.
  const meta = summary
    ? [summary.company, summary.place, when(summary.at)].filter(Boolean).join(' · ')
    : '';
  const found = job
    ? actionsFor(job, context.drafts, context.onEngine)
    : { actions: [{ label: 'Close', main: true, close: true } as Action], drafts: [] };
  const over =
    job && (job.row.state === 'applied' || (job.row.state === 'stopped' && !job.row.waits));

  return {
    title: summary ? summary.title || summary.site : 'Job',
    meta,
    name: summary ? summary.company || summary.site : 'this job',
    body: {
      component: JobBody,
      props: { read: got, canOpen: context.onEngine },
    },
    actions: found.actions,
    drafts: found.drafts,
    note: job?.row.stop === 'review' ? `Sends this to ${job.row.company || job.row.site}.` : '',
    hints: job?.row.stop === 'review' ? ['⌘↵ send'] : [],
    commands: job
      ? [
          {
            label: 'Copy link',
            icon: 'clip',
            action: {
              label: 'Copy link',
              run: () => void navigator.clipboard?.writeText(job.link),
            },
          },
          ...(over
            ? []
            : [
                {
                  label: 'Not applying',
                  icon: 'close' as const,
                  action: { label: 'Not applying', act: () => acts.notApplying(id) },
                },
              ]),
          {
            label: 'Remove',
            icon: 'archive',
            action: { label: 'Remove', act: () => acts.remove(id) },
          },
        ]
      : [],
  };
}

export const apply = defineModule<ApplyData>({
  id: 'apply',
  contract: CONTRACT,
  icon: 'apply',
  tint: 'apply',
  figureColours: [3, 1, 2],
  emptyData: { filter: 'all', list: null, profile: null },
  queried: true,
  settings: ApplySettings,
  subpages: {
    profile: SETTING.applyProfile,
    limits: SETTING.applyLimits,
    resumes: SETTING.applyResumes,
    logins: SETTING.applyLogins,
  },
  settingsRows: [
    { name: SETTING.applyPause },
    { name: SETTING.applyProfile, subpage: 'profile' },
    { name: SETTING.applyLimits, subpage: 'limits' },
    { name: SETTING.applyResumes, subpage: 'resumes' },
    { name: SETTING.applyLogins, subpage: 'logins' },
  ],
  load,
  open,
  // Events say when a job moves on; asking again covers a browser that has none.
  arriving: (value) => (value as Partial<ApplyJob>).row?.state === 'running',
  list,
  item: (data, id, context) => {
    if (id === NEW) return add(data, context);
    return id === QUESTIONS ? questions(data, context) : jobItem(data, id, context);
  },
  entries: (data) => [
    ...(data.list?.questions
      ? [{ id: QUESTIONS, label: 'Questions', hint: 'Waiting for you', section: 'Jobs' }]
      : []),
    ...(data.list?.rows ?? []).map((r) => ({
      id: r.id,
      label: jobName(r),
      hint: r.stop ? STOPS[r.stop] : STATES[r.state],
      section: 'Jobs',
    })),
  ],
  newItems: [{ id: NEW, label: 'Add links' }],
});
