/** The one place that knows Resume's query and action names and the shape of their results. */
import type { Query } from '../query';
import type {
  ResumeAbout,
  ResumeActs,
  ResumeDrawing,
  ResumeEntry,
  ResumeOverview,
  ResumePage,
  ResumeQueries,
  ResumeSkills,
  ResumeTelling,
} from './types';

export type ResumeData = {
  /** Null until read. */
  overview: ResumeOverview | null;
  about: ResumeAbout | null;
  skills: ResumeSkills | null;
};

export type TellRead = { tellings: ResumeTelling[]; next: string | null; entries: ResumeEntry[] };
export type PageRead = { page: ResumePage; drawing: ResumeDrawing | null };

export const NEW_TELL = 'new:tell';
export const NEW_TAILOR = 'new:tailor';
/** Where the tailoring form keeps what is typed. */
export const tailorKey = (name: string) => `resume:tailor:${name}`;
export const NEW_ENTRY = 'new:entry';

/** What a telling is about, when it was opened from somewhere. */
export type About = { entry?: string; highlight?: string; gap?: string };

export const tellId = (about: About = {}) => {
  const [kind, id] = Object.entries(about)[0] ?? [];
  return kind ? `${NEW_TELL}:${kind}:${id}` : NEW_TELL;
};
export const isTell = (id: string) => id === NEW_TELL || id.startsWith(`${NEW_TELL}:`);
export function aboutOf(id: string): About {
  const rest = id.slice(NEW_TELL.length + 1);
  const at = rest.indexOf(':');
  return at < 0 ? {} : { [rest.slice(0, at)]: rest.slice(at + 1) };
}

/** The draft that asks a page's body to save its PDF. */
export const saveKey = (page: string) => `resume:save:${page}`;

/** An entry's details while they are being changed. */
export const editKey = (entry: string) => `resume:entry:${entry}`;

/**
 * The one form open inside an item, such as `details:<entry>`. What is typed in it is kept apart,
 * so closing it loses nothing.
 */
export const OPEN = 'resume:open';

export const entryId = (id: string) => `entry:${id}`;
export const pageId = (id: string) => `page:${id}`;
/** A kind of role that has no page yet. */
export const kindId = (id: string) => `kind:${id}`;
/** The id in an item id of the given sort, or null. */
export const idOf = (sort: 'entry' | 'page' | 'kind', item: string) =>
  item.startsWith(`${sort}:`) ? item.slice(sort.length + 1) : null;

const ask = <K extends keyof ResumeQueries>(
  query: Query,
  name: K,
  input: ResumeQueries[K]['input'],
) => query(name, input) as Promise<ResumeQueries[K]['result']>;

export async function load(query: Query): Promise<ResumeData> {
  const [overview, about, skills] = await Promise.all([
    ask(query, 'overview', null),
    ask(query, 'about', null),
    ask(query, 'skills', null),
  ]);
  return { overview, about, skills };
}

export const readEntry = (query: Query, id: string) => ask(query, 'entry', { id });

export const readTellings = (query: Query, before: string | null = null) =>
  ask(query, 'tellings', { entry: null, before });

export async function readPage(query: Query, id: string): Promise<PageRead> {
  const page = await ask(query, 'page', { id });
  // A page being made for the first time has no drawing yet.
  const drawing = await ask(query, 'drawing', { id }).catch((error) => {
    if (page.state === 'ready') throw error;
    return null;
  });
  return { page, drawing };
}

export const readFile = (query: Query, id: string) => ask(query, 'file', { id });

async function readTell(query: Query): Promise<TellRead> {
  const [log, overview] = await Promise.all([readTellings(query), ask(query, 'overview', null)]);
  const entries = await Promise.all(overview.entries.map((e) => readEntry(query, e.id)));
  return { tellings: log.tellings, next: log.next, entries };
}

export function open(query: Query, id: string): Promise<unknown> {
  if (isTell(id)) return readTell(query);
  const entry = idOf('entry', id);
  if (entry) return readEntry(query, entry);
  const page = idOf('page', id);
  if (page) return readPage(query, page);
  return Promise.resolve(null);
}

const act = <K extends keyof ResumeActs>(name: K, input: ResumeActs[K]['input']) => ({
  name,
  input,
});

export const acts = {
  tell: (input: ResumeActs['tell']['input']) => act('tell', input),
  tellingUndo: (id: string) => act('telling_undo', { id }),
  tellingAgain: (id: string) => act('telling_again', { id }),
  entrySave: (input: ResumeActs['entry_save']['input']) => act('entry_save', input),
  entryRemove: (id: string) => act('entry_remove', { id }),
  entryUpdate: (id: string) => act('entry_update', { id }),
  highlightSave: (input: ResumeActs['highlight_save']['input']) => act('highlight_save', input),
  highlightRemove: (id: string) => act('highlight_remove', { id }),
  seen: (ids: string[]) => act('highlight_seen', { ids }),
  keep: (ids: string[]) => act('suggestion_keep', { ids }),
  drop: (ids: string[]) => act('suggestion_drop', { ids }),
  skip: (id: string) => act('question_skip', { id }),
  estimateAccept: (id: string, text: string) => act('estimate_accept', { id, text }),
  estimateDrop: (id: string) => act('estimate_drop', { id }),
  aboutSave: (about: ResumeAbout) => act('about_save', about),
  skillSave: (name: string) => act('skill_save', { name }),
  skillRemove: (name: string) => act('skill_remove', { name }),
  skillStrike: (name: string, struck: boolean) => act('skill_strike', { name, struck }),
  kindSave: (kind: ResumeActs['kind_save']['input']) => act('kind_save', kind),
  kindRemove: (id: string) => act('kind_remove', { id }),
  make: (id: string) => act('make', { id }),
  tailor: (company: string, title: string, posting: string) =>
    act('tailor', { company, title, posting }),
  makeAgain: (id: string) => act('make_again', { id }),
  pageRemove: (id: string) => act('page_remove', { id }),
  pageSave: (id: string) => act('page_save', { id }),
  lineSave: (id: string, line: string, text: string) => act('line_save', { id, line, text }),
  lineRemove: (id: string, line: string) => act('line_remove', { id, line }),
  lineUse: (id: string, line: string, instead: string | null) =>
    act('line_use', { id, line, instead }),
  changeSay: (id: string, text: string) => act('change_say', { id, text }),
  changeKeep: (id: string) => act('change_keep', { id }),
  changeDrop: (id: string) => act('change_drop', { id }),
  gapDismiss: (id: string) => act('gap_dismiss', { id }),
};
