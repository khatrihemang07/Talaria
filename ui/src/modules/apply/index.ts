import {
  type Action,
  defineModule,
  type ItemContext,
  type ItemView,
} from '../../lib/modules/types';
import ApplicationBody from './ApplicationBody.svelte';
import {
  type Application,
  type ApplicationDetail,
  type ApplyData,
  acts,
  labelOf,
  load,
  STAGES,
} from './adapter';
import FindRole from './FindRole.svelte';
import { CONTRACT } from './types';

const NEW = 'new:role';
const row = (a: Application) => ({
  id: a.id,
  title: `${a.role} at ${a.company}`,
  sub: a.place + (a.status === 'needs_approval' ? ', ready for your approval' : ''),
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
        errorField: 'c-role',
        act: () => acts.findRole(drafts.get(key) ?? ''),
      },
      { label: 'Cancel', close: true },
    ],
  };
}

function application(a: Application | ApplicationDetail, { drafts, isOn }: ItemContext): ItemView {
  const prepared = a.status === 'needs_approval' && 'match' in a ? a : null;
  const key = `apply:note:${a.id}`;
  const base = {
    title: `${a.role} at ${a.company}`,
    name: a.company,
    body: { component: ApplicationBody, props: { application: a, mailOn: isOn('mail') } },
  };
  if (!prepared) {
    return {
      ...base,
      meta: `${a.place} · ${labelOf(a.status)}, ${a.at}`,
      actions: [{ label: 'Done', main: true, close: true }],
    };
  }
  const approve: Action = {
    label: 'Approve and send',
    style: 'primary',
    main: true,
    act: () => acts.approve(a.id, drafts.get(key) ?? prepared.note ?? ''),
  };
  const skip: Action = { label: 'Skip this role', act: () => acts.skip(a.id) };
  return {
    ...base,
    meta: `${a.place} · prepared ${a.at}, needs your approval`,
    actions: [approve, skip],
    drafts: [key],
    note: `Sends this note and your ${prepared.resume} resume to ${a.company}.`,
    hints: ['⌘↵ approve'],
    commands: [
      { label: 'Review and approve', icon: 'check', action: { label: 'Review', run: () => {} } },
      { label: 'Skip this role', icon: 'close', action: skip },
    ],
  };
}

export const apply = defineModule<ApplyData>({
  id: 'apply',
  contract: CONTRACT,
  icon: 'apply',
  tint: 'apply',
  // Interview ochre, in review deep green, waiting sage.
  figureColours: [3, 1, 2],
  miniLabel: (figure) => {
    const meeting = figure.bar?.segments.find((s) => s.label === 'interview')?.display;
    return meeting ? `${figure.unit}, ${meeting} interview` : figure.unit;
  },
  emptyData: { sent: 0, applications: [] },
  load,
  list(data, filter) {
    const only = filter && filter !== 'All' ? filter : null;
    return {
      count: `${data.sent} sent`,
      filters: ['All', 'Needs approval', 'Interview', 'In review', 'Applied'],
      sections: STAGES.filter((s) => !only || s.label === only)
        .map((s) => ({
          label: s.label,
          heading: s.label,
          rows: data.applications.filter((a) => a.status === s.status).map(row),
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
    return a ? application(a, context) : null;
  },
  entries: (data) =>
    data.applications.map((a) => ({
      id: a.id,
      label: `${a.role} at ${a.company}`,
      hint: labelOf(a.status),
      section: 'Applications',
    })),
  newItems: [{ id: NEW, label: 'Find a role' }],
});
