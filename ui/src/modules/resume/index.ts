import {
  type Action,
  defineModule,
  type ItemContext,
  type ItemRead,
  type ItemView,
  type ListView,
  type Row,
} from '../../lib/modules/types';
import { SETTING } from '../../shell/setting-names';
import {
  aboutOf,
  acts,
  editKey,
  entryId,
  idOf,
  isTell,
  kindId,
  load,
  NEW_ENTRY,
  NEW_TAILOR,
  NEW_TELL,
  open,
  type PageRead,
  pageId,
  type ResumeData,
  saveKey,
  tellId,
} from './adapter';
import EntryBody from './EntryBody.svelte';
import { entryValue, inputOf, wrong } from './EntryFields.svelte';
import KindBody from './KindBody.svelte';
import NewEntry from './NewEntry.svelte';
import PageBody from './PageBody.svelte';
import ResumeSettings from './ResumeSettings.svelte';
import Summary from './Summary.svelte';
import { savesOnMac } from './save';
import Tailor from './Tailor.svelte';
import Telling from './Telling.svelte';
import {
  CONTRACT,
  type ResumeEntry,
  type ResumeEntryRow,
  type ResumeKind,
  type ResumePageRow,
} from './types';
import { counted, joined, pageState, pageTitle, when } from './words';

const entryRow = (e: ResumeEntryRow): Row => ({
  id: entryId(e.id),
  title: e.name,
  sub: joined(e.role, e.dates),
  meta: [
    e.highlights ? counted(e.highlights, 'highlight') : 'No highlights',
    e.open ? `${e.open} to answer` : '',
  ]
    .filter(Boolean)
    .join('\n'),
  ...(e.fresh ? { extra: 'New' } : {}),
});

const kindRow = (k: ResumeKind): Row =>
  k.page
    ? {
        id: pageId(k.page.id),
        title: k.name,
        sub: pageState(k.page),
        meta: k.page.state === 'ready' ? when(k.page.at) : '',
      }
    : { id: kindId(k.id), title: k.name, sub: 'Not made' };

const tailoredRow = (p: ResumePageRow): Row => ({
  id: pageId(p.id),
  title: pageTitle(p),
  sub: pageState(p),
  meta: when(p.at),
  ...(p.state === 'failed' ? { flag: 'Not made' } : {}),
});

const TELL: Action = {
  label: 'Tell it about your work',
  style: 'primary',
  main: true,
  open: { module: 'resume', id: NEW_TELL },
};

function list(data: ResumeData): ListView {
  const o = data.overview;
  const view: ListView = {
    count: '',
    sections: [],
    empty: {
      title: 'Start with what you have done',
      text: 'Tell it about a job or a project, in your own words. Your resumes are written from that.',
      action: { label: 'Tell it about your work', open: NEW_TELL, style: 'primary' },
    },
  };
  if (!o) {
    view.loading = 'Reading your work';
    return view;
  }
  const settings = { label: 'Open settings', settings: true };
  if (o.missing) view.notice = { text: o.missing, action: settings };
  const began = o.entries.length || o.tailored.length || o.telling || o.general.some((k) => k.page);
  if (!began) return view;

  view.count = o.tailoredThisWeek ? `${o.tailoredThisWeek} tailored this week` : '';
  view.summary = { component: Summary, props: { adding: o.adding, telling: o.telling } };
  view.sections = [
    { label: 'Your work', rows: o.entries.map(entryRow) },
    { label: 'Resumes', rows: o.general.map(kindRow) },
    { label: 'Tailored', rows: o.tailored.map(tailoredRow) },
  ]
    .filter((s) => s.rows.length)
    .map((s) => ({ ...s, heading: s.label }));
  return view;
}

function telling(data: ResumeData, id: string, { drafts, read }: ItemContext): ItemView {
  const key = (name: string) => `resume:tell:${name}:${id}`;
  const text = drafts.get(key('text'))?.trim() ?? '';
  const repo = drafts.get(key('repo'))?.trim() || null;
  const file = drafts.get(key('file'));
  const about = { entry: null, highlight: null, gap: null, ...aboutOf(id) };
  const send: Action = {
    label: 'Tell it',
    style: 'primary',
    main: true,
    stays: true,
    spends: true,
    // The telling shows what came of it, with its own Undo.
    quiet: true,
    errorField: 'resume-tell',
    check: () =>
      text || repo || file
        ? null
        : { field: 'resume-tell', message: 'Say something about your work first.' },
    act: () => acts.tell({ text, ...about, repo, file: file ? JSON.parse(file) : null }),
  };
  // Only a phone has tabs, and only its first has something to send.
  const writing = (drafts.get('resume:tell:tab') ?? 'tell') === 'tell';
  const gap = data.overview?.adding.find((g) => g.id === about.gap);
  return {
    title: 'Tell it about your work',
    meta: gap ? `Worth adding: ${gap.name}` : '',
    name: 'your work',
    body: { component: Telling, props: { id, read: read ?? { state: 'loading' } } },
    actions: writing ? [send] : [{ label: 'Done', main: true, close: true }],
    drafts: [key('text'), key('repo'), key('file')],
    hints: writing ? ['⌘↵ send'] : [],
  };
}

function entry(data: ResumeData, id: string, context: ItemContext): ItemView {
  const got = (context.read ?? { state: 'loading' }) as ItemRead<ResumeEntry>;
  const full = got.state === 'missing' ? undefined : got.value;
  const row = data.overview?.entries.find((e) => e.id === id);
  const name = full?.name ?? row?.name ?? 'Entry';
  const tell: Action = {
    label: 'Tell more',
    style: 'primary',
    main: true,
    open: { module: 'resume', id: tellId({ entry: id }) },
  };
  const close: Action = { label: 'Close', main: true, close: true };
  // While its details are being changed, saving them is the one thing to do.
  const key = editKey(id);
  const draft = full && context.drafts.get(key);
  const value = () => ({ ...entryValue(full!), ...JSON.parse(context.drafts.get(key) || '{}') });
  const save: Action = {
    label: 'Save details',
    style: 'primary',
    main: true,
    stays: true,
    spends: true,
    check: () => wrong(value()),
    act: () => acts.entrySave(inputOf(id, value())),
  };
  const cancel: Action = {
    label: 'Cancel',
    run: () => context.drafts.set(key, undefined),
  };
  return {
    title: name,
    meta: joined(full?.role ?? row?.role, full?.dates ?? row?.dates),
    name,
    body: { component: EntryBody, props: { read: got } },
    actions:
      got.state === 'missing'
        ? [close]
        : draft !== undefined
          ? [save, cancel]
          : [tell, { label: 'Done', close: true }],
    ...(draft !== undefined ? { drafts: [key], hints: ['⌘↵ save'] } : {}),
    commands: full
      ? [
          { label: 'Tell more', icon: 'plus', action: tell },
          ...(full.repo && !full.reading
            ? [
                {
                  label: 'Update from repository',
                  icon: 'activity' as const,
                  action: {
                    label: 'Update from repository',
                    stays: true,
                    act: () => acts.entryUpdate(id),
                  },
                },
              ]
            : []),
          {
            label: 'Remove entry',
            icon: 'archive',
            action: { label: 'Remove entry', act: () => acts.entryRemove(id) },
          },
        ]
      : [],
  };
}

/** Asks the body, which can fetch the file, to save it. */
const saveAction = (id: string, { drafts }: ItemContext): Action => ({
  label: 'Save PDF',
  style: 'primary',
  main: true,
  ...(savesOnMac() ? { stays: true, act: () => acts.pageSave(id) } : saveHere(id, drafts)),
});

/** The page's body fetches the file, as that takes a moment. */
const saveHere = (id: string, drafts: ItemContext['drafts']): Pick<Action, 'run'> => ({
  run: () => {
    if (drafts.get(saveKey(id)) !== 'busy') drafts.set(saveKey(id), 'asked');
  },
});

function page(data: ResumeData, id: string, context: ItemContext): ItemView {
  const got = (context.read ?? { state: 'loading' }) as ItemRead<PageRead>;
  const full = got.state === 'missing' ? undefined : got.value?.page;
  const general = data.overview?.general.find((k) => k.page?.id === id);
  const row = full ?? general?.page ?? data.overview?.tailored.find((p) => p.id === id);
  const title = row ? (row.company ? pageTitle(row) : row.name) : 'Resume';
  const meta = row
    ? joined(
        row.company ? 'Tailored resume' : 'General resume',
        row.state === 'ready' && row.at ? `Made ${when(row.at).toLowerCase()}` : '',
      )
    : '';
  const again = (label: string, main: boolean): Action => ({
    label,
    ...(main ? { style: 'primary' as const, main: true } : {}),
    stays: true,
    quiet: true,
    act: () => acts.makeAgain(id),
  });
  const done: Action = { label: 'Done', main: true, close: true };
  let actions: Action[] = [{ ...done, label: 'Close' }];
  if (full?.state === 'making') actions = [done];
  else if (full?.state === 'failed')
    actions = [again('Try again', true), { label: 'Done', close: true }];
  else if (full) {
    actions = [saveAction(id, context), again('Make again', false)];
  }
  return {
    title,
    meta,
    name: title,
    body: { component: PageBody, props: { read: got } },
    actions,
    commands:
      full?.state === 'ready'
        ? [
            { label: 'Save PDF', icon: 'clip', action: saveAction(id, context) },
            { label: 'Make again', icon: 'activity', action: again('Make again', false) },
            {
              label: 'Remove resume',
              icon: 'archive',
              action: { label: 'Remove resume', act: () => acts.pageRemove(id) },
            },
          ]
        : [],
  };
}

function kind(data: ResumeData, id: string): ItemView | null {
  const found = data.overview?.general.find((k) => k.id === id);
  if (!found) return null;
  const missing = data.overview?.missing ?? null;
  const empty = !data.overview?.entries.some((e) => e.highlights);
  const make: Action = {
    label: 'Make it',
    style: 'primary',
    main: true,
    stays: true,
    quiet: true,
    act: () => acts.make(id),
  };
  return {
    title: found.name,
    meta: 'General resume · not made',
    name: found.name,
    body: { component: KindBody, props: { kind: found, missing, empty } },
    actions: missing
      ? [{ label: 'Close', main: true, close: true }]
      : [empty ? TELL : make, { label: 'Cancel', close: true }],
  };
}

function tailor(data: ResumeData, { drafts }: ItemContext): ItemView {
  const key = (name: string) => `resume:tailor:${name}`;
  const keys = {
    company: key('company'),
    title: key('title'),
    posting: key('posting'),
    before: key('before'),
  };
  const posting = drafts.get(keys.posting)?.trim() ?? '';
  const send: Action = {
    label: 'Tailor my resume',
    style: 'primary',
    main: true,
    stays: true,
    spends: true,
    quiet: true,
    errorField: 'resume-posting',
    check: () =>
      posting ? null : { field: 'resume-posting', message: 'Paste the job posting first.' },
    act: () => {
      drafts.set(keys.before, JSON.stringify((data.overview?.tailored ?? []).map((p) => p.id)));
      return acts.tailor(
        drafts.get(keys.company)?.trim() ?? '',
        drafts.get(keys.title)?.trim() ?? '',
        posting,
      );
    },
  };
  const missing = data.overview?.missing ?? null;
  return {
    title: 'Tailor for a job',
    meta: 'One page, written for this posting from your highlights.',
    name: 'the new resume',
    body: { component: Tailor, props: { keys, missing } },
    actions: missing
      ? [{ label: 'Close', main: true, close: true }]
      : [send, { label: 'Cancel', close: true }],
    drafts: [keys.company, keys.title, keys.posting],
    hints: missing ? [] : ['⌘↵ tailor'],
  };
}

function newEntry({ drafts }: ItemContext): ItemView {
  const draftKey = 'resume:new:entry';
  const value = () => ({ ...entryValue(null), ...JSON.parse(drafts.get(draftKey) || '{}') });
  const add: Action = {
    label: 'Add entry',
    style: 'primary',
    main: true,
    check: () => wrong(value()),
    act: () => acts.entrySave(inputOf(null, value())),
  };
  return {
    title: 'Add an entry',
    meta: 'A job, project, degree, position or achievement.',
    name: 'the new entry',
    body: { component: NewEntry, props: { draftKey } },
    drafts: [draftKey],
    hints: ['⌘↵ add'],
    actions: [add, { label: 'Cancel', close: true }],
  };
}

export const resume = defineModule<ResumeData>({
  id: 'resume',
  contract: CONTRACT,
  icon: 'resume',
  tint: 'resume',
  miniLabel: () => 'resumes tailored',
  emptyData: { overview: null, about: null, skills: null },
  load,
  open,
  readsForm: isTell,
  // Events say when work moves on; asking again covers a browser that has none.
  arriving: (value) => {
    // A kind of role with no page has nothing to read.
    if (!value) return false;
    const v = value as { tellings?: { state: string }[]; reading?: boolean } & Partial<PageRead>;
    return (
      !!v.tellings?.some((t) => t.state === 'working') ||
      !!v.reading ||
      v.page?.state === 'making' ||
      !!v.page?.change?.working
    );
  },
  settings: ResumeSettings,
  subpages: {
    about: SETTING.resumeAbout,
    kinds: SETTING.resumeKinds,
    skills: SETTING.resumeSkills,
  },
  settingsRows: [
    { name: SETTING.resumeAbout, subpage: 'about' },
    { name: SETTING.resumeKinds, subpage: 'kinds' },
    { name: SETTING.resumeSkills, subpage: 'skills' },
  ],
  list,
  item(data, id, context) {
    if (isTell(id)) return telling(data, id, context);
    if (id === NEW_TAILOR) return tailor(data, context);
    if (id === NEW_ENTRY) return newEntry(context);
    const e = idOf('entry', id);
    if (e) return entry(data, e, context);
    const p = idOf('page', id);
    if (p) return page(data, p, context);
    const k = idOf('kind', id);
    return k ? kind(data, k) : null;
  },
  entries: (data) => {
    const o = data.overview;
    if (!o) return [];
    return [
      ...o.entries.map((e) => ({
        id: entryId(e.id),
        label: e.name,
        hint: joined(e.role, e.dates),
        section: 'Your work',
      })),
      ...o.general.map((k) => ({
        id: k.page ? pageId(k.page.id) : kindId(k.id),
        label: k.name,
        hint: 'General resume',
        section: 'Resumes',
      })),
      ...o.tailored.map((p) => ({
        id: pageId(p.id),
        label: pageTitle(p),
        hint: 'Tailored resume',
        section: 'Resumes',
      })),
    ];
  },
  newItems: [
    { id: NEW_TELL, label: 'Tell it about your work', short: 'Tell' },
    { id: NEW_TAILOR, label: 'Tailor for a job', short: 'Tailor' },
    { id: NEW_ENTRY, label: 'Add an entry by hand', short: 'Add' },
  ],
});
