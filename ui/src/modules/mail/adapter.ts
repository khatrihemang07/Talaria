/**
 * The one place that knows Mail's query and action names and their JSON. Replace the local types
 * with the generated ones, and these names with the engine's, when wiring up.
 */
export type Message = {
  id: string;
  from: string;
  org: string;
  subject: string;
  at: string;
  unread: boolean;
  replied: boolean;
  body: string[];
  draft: string | null;
  needsReply: boolean;
};
export type MailData = { account: string; messages: Message[] };

export const QUERY = 'list';
export const acts = {
  send: (id: string, text: string) => ({ name: 'send', input: { id, text } }),
  archive: (id: string) => ({ name: 'archive', input: { id } }),
  noReply: (id: string) => ({ name: 'no_reply', input: { id } }),
  compose: (to: string, subject: string, body: string) => ({
    name: 'compose',
    input: { to, subject, body },
  }),
};
