/** The one place that knows Auto Apply's query and action names and the shape of their results. */
import type { Query } from '../query';
import type {
  ApplyActs,
  ApplyFilter,
  ApplyGiven,
  ApplyList,
  ApplyProfile,
  ApplyQueries,
} from './types';

export type ApplyData = {
  /** The filter these rows were read with. */
  filter: ApplyFilter;
  /** The first page's counts and word on what holds things up; null until read. */
  list: ApplyList | null;
  profile: ApplyProfile | null;
};

export const FILTERS: Record<string, ApplyFilter> = {
  All: 'all',
  'Needs you': 'needs_you',
  Queued: 'queued',
  Applied: 'applied',
  Over: 'over',
};

/** Ids that are not a job's. */
export const QUESTIONS = 'questions';
export const NEW = 'new:links';

const ask = <K extends keyof ApplyQueries>(
  query: Query,
  name: K,
  input: ApplyQueries[K]['input'],
) => query(name, input) as Promise<ApplyQueries[K]['result']>;

export async function load(
  query: Query,
  view: { filter: string; pages: number } = { filter: '', pages: 1 },
): Promise<ApplyData> {
  const filter = FILTERS[view.filter] ?? 'all';
  const read = async () => {
    const list = await ask(query, 'list', { filter });
    const rows = [...list.rows];
    let next = list.next;
    for (let n = 1; n < view.pages && next; n++) {
      const page = await ask(query, 'list', { filter, before: next });
      rows.push(...page.rows);
      next = page.next;
    }
    return { ...list, rows, next };
  };
  const [list, profile] = await Promise.all([read(), ask(query, 'profile', null)]);
  return { filter, list, profile };
}

export const open = (query: Query, id: string) =>
  id === QUESTIONS ? ask(query, 'questions', null) : ask(query, 'job', { id });

export const picture = (query: Query, id: string, page: number) =>
  ask(query, 'picture', { id, page });

const act = <K extends keyof ApplyActs>(name: K, input: ApplyActs[K]['input']) => ({ name, input });

export const acts = {
  add: (links: string, review: boolean, tailor: boolean, resume: string | null) =>
    act('add', { links, review, tailor, resume }),
  answer: (answers: ApplyGiven[]) => act('answer', { answers }),
  tell: (id: string, text: string) => act('tell', { id, text }),
  tryAgain: (id: string) => act('try_again', { id }),
  applyAnyway: (id: string) => act('apply_anyway', { id }),
  send: (id: string) => act('send', { id }),
  markApplied: (id: string) => act('mark_applied', { id }),
  notApplying: (id: string) => act('not_applying', { id }),
  remove: (id: string) => act('remove', { id }),
  openBrowser: (id: string) => act('open_browser', { id }),
  openResume: (id: string) => act('resume_open', { id }),
  pick: (company: string, keep: string[]) => act('pick', { company, keep }),
  pause: () => act('pause', null),
  resume: () => act('resume', null),
  factSave: (fact: ApplyActs['fact_save']['input']) => act('fact_save', fact),
  factRemove: (id: string) => act('fact_remove', { id }),
  limitsSave: (limits: ApplyActs['limits_save']['input']) => act('limits_save', limits),
  resumeAdd: (name: string, about: string, data: string) =>
    act('resume_add', { name, about, data }),
  resumeSave: (resume: ApplyActs['resume_save']['input']) => act('resume_save', resume),
  resumeRemove: (id: string) => act('resume_remove', { id }),
  loginRemove: (id: string) => act('login_remove', { id }),
  import: (text: string) => act('import', { text }),
  importAccept: () => act('import_accept', null),
  importDrop: () => act('import_drop', null),
};
