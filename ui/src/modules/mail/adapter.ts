/** The one place that knows Mail's query and action names and the shape of what they return. */
import type { Query } from '../query';
import type { MailActs, MailDetail, MailList, MailQueries } from './types';

export type Message = MailDetail;
export type Tone = NonNullable<MailDetail['draft']>['tone'];
export type MailData = { account: string; messages: Message[] };

const ask = <K extends keyof MailQueries>(query: Query, name: K, input: MailQueries[K]['input']) =>
  query(name, input) as Promise<MailQueries[K]['result']>;

/** The list carries no bodies, so each mail is read as well. */
export async function load(query: Query): Promise<MailData> {
  const list: MailList = await ask(query, 'list', {});
  const messages = await Promise.all(list.mails.map((m) => ask(query, 'read', { id: m.id })));
  return { account: list.account, messages };
}

const act = <K extends keyof MailActs>(name: K, input: MailActs[K]['input']) => ({ name, input });

export const acts = {
  reply: (id: string, text: string) => act('reply', { id, text }),
  archive: (id: string) => act('archive', { id }),
  noReply: (id: string) => act('no_reply_needed', { id }),
  writeReply: (id: string, tone: Tone) => act('write_reply', { id, tone }),
  stopWriting: (id: string) => act('stop_writing', { id }),
  send: (to: string, subject: string, body: string) => act('send', { to, subject, body }),
};
