import {
  type Action,
  defineModule,
  type ItemContext,
  type ItemView,
} from '../../lib/modules/types';
import ApplicationBody from './ApplicationBody.svelte';
import { type Application, type ApplyData, acts, QUERY, type Status } from './adapter';
import FindRole from './FindRole.svelte';

const NEW = 'new:role';
const STAGES: Status[] = ['Needs approval', 'Interview', 'In review', 'Applied', 'Skipped'];
const sent = (data: ApplyData) =>
  data.applications.filter((a) => a.status !== 'Needs approval' && a.status !== 'Skipped').length;

const row = (a: Application) => ({
  id: a.id,
  title: `${a.role} at ${a.company}`,
  sub: a.place + (a.status === 'Needs approval' ? ', ready for your approval' : ''),
  meta: a.at,
});

function findRole({ drafts }: ItemContext): ItemView {
  const key = `apply:${NEW}:role`;
  return {
    title: 'Find a role',
    meta: '',
    name: 'the search',
    body: { component: FindRole, props: {} },
    drafts: [key],
    hints: ['⌘↵ confirm'],
    actions: [
      {
        label: 'Start looking',
        style: 'primary',
        main: true,
        check: () =>
          drafts.get(key)?.trim()
            ? null
            : { field: 'c-role', message: 'Describe the role you want.' },
        act: () => acts.findRole(drafts.get(key) ?? ''),
      },
      { label: 'Cancel', close: true },
    ],
  };
}

function application(data: ApplyData, a: Application, { drafts, isOn }: ItemContext): ItemView {
  const ask = a.status === 'Needs approval';
  const key = `apply:note:${a.id}`;
  const approve: Action = {
    label: 'Approve and send',
    style: 'primary',
    main: true,
    act: () => acts.approve(a.id, drafts.get(key) ?? a.note ?? ''),
  };
  const skip: Action = { label: 'Skip this role', act: () => acts.skip(a.id) };
  const message: Action | null =
    a.status === 'Interview' && a.messageId && isOn('mail')
      ? {
          label: 'Open the message',
          style: 'primary',
          main: true,
          open: { module: 'mail', id: a.messageId },
        }
      : null;
  return {
    title: `${a.role} at ${a.company}`,
    meta: `${a.place} · ${ask ? `prepared ${a.at}, needs your approval` : `${a.status}, ${a.at}`}`,
    name: a.company,
    body: { component: ApplicationBody, props: { application: a } },
    actions: ask ? [approve, skip] : [message ?? { label: 'Done', main: true, close: true }],
    drafts: ask ? [key] : [],
    note: ask ? `Sends this note and your ${data.resume} resume to ${a.company}.` : '',
    hints: ask ? ['⌘↵ approve'] : [],
    commands: ask
      ? [
          {
            label: 'Review and approve',
            icon: 'check',
            action: { label: 'Review', run: () => {} },
          },
          { label: 'Skip this role', icon: 'close', action: skip },
        ]
      : [],
  };
}

export const apply = defineModule<ApplyData>({
  id: 'apply',
  icon: 'apply',
  tint: 'apply',
  emptyData: { resume: '', applications: [] },
  load: async (query) => (await query(QUERY)) as ApplyData,
  list(data, filter) {
    const only = filter && filter !== 'All' ? filter : null;
    return {
      count: `${sent(data)} sent`,
      filters: ['All', 'Needs approval', 'Interview', 'In review', 'Applied'],
      sections: STAGES.filter((s) => !only || s === only)
        .map((s) => ({
          label: s,
          heading: s,
          rows: data.applications.filter((a) => a.status === s).map(row),
        }))
        .filter((s) => s.rows.length),
      empty: {
        title: 'Nothing here',
        text:
          only === 'Needs approval'
            ? 'New matches appear here before anything is sent.'
            : 'No applications at this stage.',
      },
    };
  },
  item(data, id, context) {
    if (id === NEW) return findRole(context);
    const a = data.applications.find((x) => x.id === id);
    return a ? application(data, a, context) : null;
  },
  entries: (data) =>
    data.applications.map((a) => ({
      id: a.id,
      label: `${a.role} at ${a.company}`,
      hint: a.status,
      section: 'Applications',
    })),
  newItems: [{ id: NEW, label: 'Find a role' }],
});
