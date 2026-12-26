/** The one place that knows Mail's query and action names and the shape of what they return. */
import type { Query } from '../query';
import { forget } from './safety';
import type {
  MailActs,
  Mailbox,
  MailConversation,
  MailFilter,
  MailList,
  MailQueries,
  MailRow,
  MailTone,
} from './types';

export type Conversation = MailConversation;
export type Message = MailConversation['messages'][number];
export type Tone = MailTone;
export type MailData = {
  /** The filter these rows were read with. */
  filter: MailFilter;
  mailbox: Mailbox | null;
  /** Unread conversations in the inbox. */
  unread: number;
  rows: MailRow[];
  next: string | null;
};

export const FILTERS: Record<string, MailFilter> = {
  Inbox: 'inbox',
  Unread: 'unread',
  'All mail': 'all',
};

const ask = <K extends keyof MailQueries>(query: Query, name: K, input: MailQueries[K]['input']) =>
  query(name, input) as Promise<MailQueries[K]['result']>;

/** The Undo of sending a mail, whoever sent it and whenever. The engine names it by the mail. */
export const undoOf = (message: string) => ({ module: 'mail', token: `send:${message}` });
export const sentBy = (token: string) => token.slice(token.indexOf(':') + 1);

export async function load(
  query: Query,
  view: { filter: string; pages: number } = { filter: '', pages: 1 },
): Promise<MailData> {
  const filter = FILTERS[view.filter] ?? 'inbox';
  let page: MailList = await ask(query, 'list', { filter });
  const rows = [...page.rows];
  for (let n = 1; n < view.pages && page.next; n++) {
    page = await ask(query, 'list', { filter, before: page.next });
    rows.push(...page.rows);
  }
  // Disconnected, or its data removed: nothing about that mail is kept here either.
  if (page.mailbox.status.state === 'disconnected') forget();
  return { filter, mailbox: page.mailbox, unread: page.unread, rows, next: page.next };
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
};
