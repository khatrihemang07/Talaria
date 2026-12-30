/** The one place that knows Mail's query and action names and the shape of what they return. */
import type { Query } from '../query';
import { forget } from './safety';
import type {
  MailActs,
  Mailbox,
  MailConversation,
  MailFolderView,
  MailInbox,
  MailItem,
  MailList,
  MailOverview,
  MailPlace,
  MailQueries,
  MailSearch,
  MailTone,
} from './types';

export type Conversation = MailConversation;
export type Message = MailConversation['messages'][number];
export type Tone = MailTone;
export type Item = MailItem;
/** What the screen shows: the inbox, `folder:<id>`, `all`, `unread`, `starred`, `sent`, `search`. */
export type View = {
  place?: string;
  q?: string;
  open?: string;
  reply?: boolean;
  /** The section whose archived are shown. */
  archived?: string;
  /** The further pages asked for of each section. */
  paged?: Record<string, number>;
};

export type MailData = {
  /** What these were read for. */
  place: string;
  q: string;
  mailbox: Mailbox | null;
  overview: MailOverview | null;
  inbox: MailInbox | null;
  folder: MailFolderView | null;
  /** All mail, Unread, Starred or Sent. */
  items: MailItem[];
  next: string | null;
  found: MailSearch | null;
};

export const NOTHING: MailData = {
  place: 'inbox',
  q: '',
  mailbox: null,
  overview: null,
  inbox: null,
  folder: null,
  items: [],
  next: null,
  found: null,
};

export const PLACES = [
  'all',
  'unread',
  'starred',
  'sent',
  'waiting',
  'unsorted',
  'unsure',
] as const;
export const folderOf = (place: string) => (place.startsWith('folder:') ? place.slice(7) : null);

const ask = <K extends keyof MailQueries>(query: Query, name: K, input: MailQueries[K]['input']) =>
  query(name, input) as Promise<MailQueries[K]['result']>;

/** The Undo of sending a mail, whoever sent it and whenever. The engine names it by the mail. */
export const undoOf = (message: string) => ({ module: 'mail', token: `send:${message}` });
export const sentBy = (token: string) => token.slice(token.indexOf(':') + 1);

export async function load(
  query: Query,
  view: { pages: number; state?: unknown; saved?: boolean } = { pages: 1 },
): Promise<MailData> {
  const state = (view.state ?? {}) as View;
  const place = state.place ?? 'inbox';
  const q = place === 'search' ? (state.q ?? '').trim() : '';
  const overview = await queries.overview(query);
  // Disconnected, or its data removed: nothing about that mail is kept here either.
  if (overview.mailbox.status.state === 'disconnected' && !view.saved) {
    forget();
    localStorage.removeItem('talaria.drafts');
  }
  const data: MailData = { ...NOTHING, place, q, mailbox: overview.mailbox, overview };
  // Always, so that the command menu has something to offer from anywhere.
  data.inbox = await ask(query, 'inbox', null);
  const folder = folderOf(place);
  if (folder) {
    // Removed or merged since.
    const input = { id: folder, archived: state.archived };
    data.folder = await ask(query, 'folder', input).catch((error) => {
      if ((error as { code?: string }).code === 'not_found') return null;
      throw error;
    });
    for (const section of data.folder?.sections ?? []) {
      // Read again from the first page on, so that what was shown stays in step.
      for (let n = 0; n < (state.paged?.[section.id] ?? 0) && section.next; n++) {
        const further = { ...input, section: section.id, before: section.next };
        const [page] = (await ask(query, 'folder', further)).sections;
        if (!page) break;
        section.items = [...section.items, ...page.items];
        section.more = page.more;
        section.next = page.next;
      }
    }
  } else if (q) {
    data.found = await ask(query, 'search', { text: q });
  } else if (
    (PLACES as readonly string[]).includes(place) ||
    // With sorting off the inbox is a plain list, and a whole one: what lies nowhere, paged.
    (place === 'inbox' && !overview.sorting.on)
  ) {
    const list = { place: (place === 'inbox' ? 'unsure' : place) as MailPlace };
    let page: MailList = await ask(query, 'list', list);
    data.items = [...(page.items ?? [])];
    for (let n = 1; n < view.pages && page.next; n++) {
      page = await ask(query, 'list', { ...list, before: page.next });
      data.items.push(...(page.items ?? []));
    }
    data.next = page.next;
  }
  return data;
}

/** Every item read, each once. */
export function allItems(data: MailData): MailItem[] {
  const seen = new Map<string, MailItem>();
  for (const item of [
    ...(data.inbox?.needs ?? []),
    ...(data.inbox?.unsure ?? []),
    ...(data.folder?.sections.flatMap((s) => s.items) ?? []),
    ...data.items,
    ...(data.found?.items ?? []),
  ])
    if (!seen.has(item.id)) seen.set(item.id, item);
  return [...seen.values()];
}

export const conversation = (query: Query, id: string) => ask(query, 'conversation', { id });

const act = <K extends keyof MailActs>(name: K, input: MailActs[K]['input']) => ({ name, input });

export const acts = {
  opened: (id: string) => act('opened', { id }),
  archive: (id: string) => act('archive', { id }),
  toInbox: (id: string) => act('to_inbox', { id }),
  /** `to` is what the user was shown: the engine refuses if the mail would now go elsewhere. */
  reply: (id: string, text: string, all: boolean, written: number | null, to: string[]) => {
    const input = { id, text, all, written, to };
    return act('reply', input);
  },
  send: (to: string, subject: string, body: string) => act('send', { to, subject, body }),
  sendAgain: (message: string) => act('send_again', { id: message }),
  discard: (message: string) => act('discard_unsent', { id: message }),
  writeReply: (id: string, tone: Tone, instruction: string) =>
    act('write_reply', { id, tone, instruction }),
  stopWriting: (id: string) => act('stop_writing', { id }),
  fileGet: (message: string, file: string) => act('file_get', { message, file }),
  fileSave: (message: string, file: string) => act('file_save', { message, file }),
  checkNow: () => act('check_now', null),
  connect: (client: string) => act('connect', { client }),
  connectCancel: () => act('connect_cancel', null),
  disconnect: () => act('disconnect', null),

  done: (ids: string[]) => act('done', { ids }),
  drop: (ids: string[], reason: string) => act('drop', { ids, reason }),
  reopen: (ids: string[]) => act('reopen', { ids }),
  archiveAll: (ids: string[]) => act('archive', { ids }),
  backToInbox: (ids: string[]) => act('to_inbox', { ids }),
  trash: (ids: string[]) => act('trash', { ids }),
  restore: (ids: string[]) => act('restore', { ids }),
  star: (ids: string[], on: boolean) => act('star', { ids, on }),
  unread: (ids: string[], on: boolean) => act('unread', { ids, on }),
  say: (id: string, text: string) => act('say', { id, text }),
  ignore: (company: string) => act('ignore', { company }),
  unignore: (company: string) => act('unignore', { company }),
  move: (ids: string[], section: string, only = false) => act('move', { ids, section, only }),
  folderSave: (input: MailActs['folder_save']['input']) => act('folder_save', input),
  folderMerge: (from: string, into: string) => act('folder_merge', { from, into }),
  folderOrder: (id: string, parent: string | null, before: string | null) =>
    act('folder_order', { id, parent, before }),
  folderHide: (id: string, on: boolean) => act('folder_hide', { id, on }),
  folderRemove: (id: string) => act('folder_remove', { id }),
  sortingOn: () => act('sorting_on', null),
  sortingAgain: () => act('sorting_again', null),
  keepFromAi: (address: string, on: boolean) => act('keep_from_ai', { address, on }),
  readAgain: (id: string) => act('read_again', { id }),
};

/** Mail's queries, for any of its screens. `host.query` is such a `query`. */
export const queries = {
  overview: (query: Query) => ask(query, 'overview', null),
  sorting: (query: Query) => ask(query, 'sorting', null),
  folderPreview: (query: Query, input: MailQueries['folder_preview']['input']) =>
    ask(query, 'folder_preview', input),
  /** A sender's icon as a `data:` URL, if there is one. */
  icon: (query: Query, domain: string) =>
    query('icon', { domain }) as Promise<{ picture: string | null }>,
};
