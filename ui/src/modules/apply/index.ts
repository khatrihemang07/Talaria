import {
  type Action,
  defineModule,
  type ItemContext,
  type ItemRead,
  type ItemView,
  type ListView,
} from '../../lib/modules/types';
import { SETTING } from '../../shell/setting-names';
import AddLinks from './AddLinks.svelte';
import AiCosts from './AiCosts.svelte';
import ApplySettings from './ApplySettings.svelte';
import { actionsFor } from './actions';
import { type ApplyData, acts, load, NEW, open, QUESTIONS } from './adapter';
import { sendAnswers } from './answering';
import { copyText } from './copy';
import HeaderTools from './HeaderTools.svelte';
import JobBody from './JobBody.svelte';
import JobPage from './JobPage.svelte';
import LiveBar from './LiveBar.svelte';
import { links } from './links';
import Questions from './Questions.svelte';
import Screen from './Screen.svelte';
import { type ApplyJob, type ApplyMissing, type ApplyQuestions, CONTRACT } from './types';
import { DEFAULT_VIEW, listInput } from './view';
import { isOver, jobName, markOf, STATES, STOPS, underTitle, when } from './words';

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

function list(data: ApplyData): ListView {
  const view: ListView = {
    count: '',
    sections: [],
    empty: { title: 'No jobs yet', text: 'Paste links to jobs you want.' },
  };
  const l = data.list;
  if (!l) return view;
  view.more = l.next !== null;
  const missing = ORDER.find((m) => l.missing.includes(m));
  if (missing) {
    const { text, label, subpage } = MISSING[missing];
    view.notice = { text, ...(label ? { action: { label, settings: subpage ?? true } } : {}) };
  } else if (l.paused) {
    view.notice = {
      text: 'Paused. Nothing is applied until you resume.',
      action: { label: 'Resume', act: acts.resume() },
    };
  } else if (l.held) view.notice = { text: l.held };
  return view;
}

function add(data: ApplyData, { drafts }: ItemContext): ItemView {
  const key = (name: string) => `apply:${NEW}:${name}`;
  const text = drafts.get(key('links')) ?? '';
  // The box asks the engine what each line is, and says how many are new.
  const known = drafts.get(key('fresh'));
  const count = known === undefined ? links(text).length : Number(known);
  const start = drafts.get(key('when')) === 'now';
  const tailoring = !!data.list?.tailoring;
  const send: Action = {
    label: count
      ? `Add ${start ? 'and start ' : ''}${count === 1 ? '1 link' : `${count} links`}`
      : 'Add links',
    style: 'primary',
    main: true,
    errorField: 'apply-links',
    check: () =>
      text.trim() ? null : { field: 'apply-links', message: 'Paste at least one link.' },
    act: () => {
      const resume = drafts.get(key('resume')) || null;
      // A resume the user chose is sent as it is.
      const tailor = tailoring && !resume && !!drafts.get(key('tailor'));
      return acts.add(text, !!drafts.get(key('review')), tailor, resume, start);
    },
  };
  return {
    title: 'Add links',
    meta: '',
    name: 'the new links',
    body: { component: AddLinks, props: { resumes: data.profile?.resumes ?? [], tailoring } },
    drafts: ['links', 'review', 'tailor', 'resume', 'when', 'fresh'].map(key),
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

function jobItem(data: ApplyData, id: string, context: ItemContext): ItemView {
  const got = (context.read ?? { state: 'loading' }) as ItemRead<ApplyJob>;
  const job = got.state === 'missing' ? undefined : got.value;
  const summary = job?.row ?? data.list?.rows.find((r) => r.id === id);
  // Where it stands is said first in the body.
  const meta = summary
    ? [underTitle(summary), summary.place, when(summary.at, context.today)]
        .filter(Boolean)
        .join(' · ')
    : '';
  const set = context.drafts.set;
  const found = job
    ? actionsFor(job, context.drafts.get, context.onEngine, data, set, context.isOn('mail'))
    : { actions: [{ label: 'Close', close: true } as Action], drafts: [] };
  const full: Action = { label: 'Open full page', page: { module: 'apply', id } };
  const title = summary ? summary.title || summary.site : 'Job';

  return {
    title,
    meta,
    name: summary ? summary.company || summary.site : 'this job',
    body: { component: JobBody, props: { read: got, canOpen: context.onEngine } },
    actions: job ? [...found.actions, full] : found.actions,
    drafts: found.drafts,
    note: job?.row.stop === 'review' ? `Sends this to ${job.row.company || job.row.site}.` : '',
    hints: job?.row.stop === 'review' ? ['⌘↵ send'] : [],
    commands: job
      ? [
          { label: 'Open full page', icon: 'side' as const, action: full },
          {
            label: 'Copy link',
            icon: 'clip' as const,
            action: {
              label: 'Copy link',
              run: () => void copyText(job.link),
            },
          },
          ...(isOver(job.row) || job.row.state === 'running'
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
            icon: 'archive' as const,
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
  emptyData: { input: listInput(DEFAULT_VIEW), list: null, profile: null, readAt: 0 },
  queried: true,
  settings: ApplySettings,
  aiUsage: AiCosts,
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
  screen: Screen,
  tools: HeaderTools,
  page: {
    title: (data, id, read) => {
      const row =
        (read?.value as ApplyJob | undefined)?.row ?? data.list?.rows.find((r) => r.id === id);
      return row ? row.company || row.site : 'Job';
    },
    component: JobPage,
  },
  // Not on the running job's own page, which says all of it.
  bar: (data, shown) =>
    data.list?.now && data.list.now.id !== shown ? { component: LiveBar, props: {} } : null,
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
      hint:
        r.stop && !r.again
          ? STOPS[r.stop].title
          : r.again || r.heard
            ? markOf(r).label
            : STATES[r.state],
      section: 'Jobs',
    })),
  ],
  newItems: [{ id: NEW, label: 'Add links' }],
});
