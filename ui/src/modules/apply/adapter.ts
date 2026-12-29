/** The one place that knows Auto Apply's query and action names and the shape of their results. */
import type { Query } from '../query';
import type {
  ApplyActs,
  ApplyGiven,
  ApplyList,
  ApplyListInput,
  ApplyProfile,
  ApplyQueries,
} from './types';
import { listInput, viewOf } from './view';

export type ApplyData = {
  /** What these rows were asked with. */
  input: ApplyListInput;
  /** The first page's counts and word on what holds things up; null until read. */
  list: ApplyList | null;
  profile: ApplyProfile | null;
  /** When it was read, so that the running job's time can go on counting. */
  readAt: number;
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
  view: { filter: string; pages: number; state?: unknown } = { filter: '', pages: 1 },
): Promise<ApplyData> {
  const input = listInput(viewOf(view.state));
  const read = async () => {
    const list = await ask(query, 'list', input);
    const rows = [...list.rows];
    let next = list.next;
    for (let n = 1; n < view.pages && next; n++) {
      const page = await ask(query, 'list', { ...input, before: next });
      // A later page is a later answer: a job that has moved since is not listed twice.
      rows.push(...page.rows.filter((r) => !rows.some((have) => have.id === r.id)));
      next = page.next;
    }
    return { ...list, rows, next };
  };
  const [list, profile] = await Promise.all([read(), ask(query, 'profile', null)]);
  return { input, list, profile, readAt: Date.now() };
}

export const open = (query: Query, id: string) =>
  id === QUESTIONS ? ask(query, 'questions', null) : ask(query, 'job', { id });

export const picture = (query: Query, id: string, page: number, after: boolean) =>
  ask(query, 'picture', { id, page, after });

export const queries = {
  choices: (query: Query, input: ApplyQueries['choices']['input']) => ask(query, 'choices', input),
  check: (query: Query, text: string) => ask(query, 'check', { text }),
  costs: (query: Query, period: ApplyQueries['costs']['input']['period']) =>
    ask(query, 'costs', { period }),
  live: (query: Query) => ask(query, 'live', null),
  livePicture: (query: Query) => ask(query, 'live_picture', null),
  resumeDrawing: (query: Query, id: string) => ask(query, 'resume_drawing', { id }),
};

const act = <K extends keyof ApplyActs>(name: K, input: ApplyActs[K]['input']) => ({ name, input });

export const acts = {
  add: (links: string, review: boolean, tailor: boolean, resume: string | null, start: boolean) =>
    act('add', { links, review, tailor, resume, start }),
  start: (ids: string[]) => act('start', { ids }),
  reorder: (id: string, place: { before?: string; after?: string; first?: boolean }) =>
    act('reorder', { id, before: null, after: null, first: false, ...place }),
  change: (input: ApplyActs['change']['input']) => act('change', input),
  stop: (id: string) => act('stop', { id }),
  companySave: (id: string, company: string) => act('company_save', { id, company }),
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
  mailYes: (id: string) => act('mail_yes', { id }),
  mailOther: (id: string, job: string | null) => act('mail_other', { id, job }),
  mailDone: (id: string) => act('mail_done', { id }),
};
