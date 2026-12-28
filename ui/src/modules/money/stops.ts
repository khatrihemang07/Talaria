/** A stopped statement as an item: what it says and what can be done about it. */
import type { Action, Drafts, ItemContext, ItemRead, ItemView } from '../../lib/modules/types';
import { act, type MoneyData } from './adapter';
import StopBody from './StopBody.svelte';
import type { MoneyStop } from './types';

export const stopKey = (id: string, name: string) => `money:stop:${id}:${name}`;

/** Also what Return does in the password box. */
export function openStatement(id: string, drafts: Drafts): Action {
  const password = () => drafts.get(stopKey(id, 'password')) ?? '';
  return {
    label: 'Open statement',
    style: 'primary',
    main: true,
    doing: 'Opening…',
    // The engine takes it and tries it a moment later: the dialog stays until it knows.
    stays: true,
    errorField: 'stop-password',
    check: () => (password() ? null : { field: 'stop-password', message: 'Type the password.' }),
    act: () =>
      act('password', { id, password: password(), keep: drafts.get(stopKey(id, 'keep')) !== 'no' }),
  };
}

function actions(stop: MoneyStop, drafts: Drafts): Action[] {
  const id = stop.row.id;
  const read = (name: string) => drafts.get(stopKey(id, name));
  const out: Action = { label: 'Leave it out', act: () => act('leave_out', { id }) };
  if (stop.row.kind === 'password') return [openStatement(id, drafts), out];
  if (stop.row.kind === 'account') {
    return [
      {
        label: stop.accounts.length > 1 ? 'Accept accounts' : 'Accept account',
        style: 'primary',
        main: true,
        doing: 'Adding…',
        act: () =>
          act('accept_account', {
            id,
            accounts: stop.accounts.map((a) => ({
              id: a.id,
              name: (read(`name:${a.id}`) ?? a.name).trim() || a.name,
              kind: (read(`kind:${a.id}`) as typeof a.kind) ?? a.kind,
              same: read(`same:${a.id}`) || null,
            })),
          }),
      },
      out,
    ];
  }
  return [
    {
      label: 'Count it anyway',
      style: 'primary',
      main: true,
      doing: 'Counting…',
      act: () => act('count_anyway', { id }),
    },
    out,
  ];
}

export function stopItem(data: MoneyData, id: string, context: ItemContext): ItemView {
  const got = (context.read ?? { state: 'loading' }) as ItemRead<MoneyStop>;
  const stop = got.state === 'missing' ? undefined : got.value;
  const row = stop?.row ?? data.overview?.stops.find((s) => s.id === id);
  const names = ['password', 'keep'];
  for (const a of stop?.accounts ?? []) names.push(`name:${a.id}`, `kind:${a.id}`, `same:${a.id}`);
  return {
    title: row?.title ?? (got.state === 'missing' ? 'Not found' : 'A statement'),
    meta: row?.detail ?? '',
    name: 'this statement',
    body: { component: StopBody, props: { read: got, id } },
    actions: stop?.trying
      ? [{ label: 'Opening…', style: 'primary', run: () => {} }]
      : stop
        ? actions(stop, context.drafts)
        : [{ label: 'Done', main: true, close: true }],
    drafts: names.map((n) => stopKey(id, n)),
  };
}
