/**
 * A mail taken back goes into the box it was written in, and its held copy goes. The words are
 * never lost and never in both places: the copy goes first, and only then is the box filled from
 * what was read of it. What is already being written is never written over.
 */
import { ApiError } from '../../lib/client/client';
import type { Drafts, Undone } from '../../lib/modules/types';
import { acts, type Conversation, type Message, sentBy } from './adapter';
import { KEEP_OWN, replyTo, together } from './reply';

export const NEW = 'new:mail';
const FORM = ['to', 'subject', 'body'].map((k) => `mail:${NEW}:${k}`);

/** A new mail is a conversation of its own, named after it. */
export const isNew = (c: Conversation, message: Message) => c.id === message.id;

/**
 * Discards the held copy and puts its words back. False, with the copy kept, if another new mail is
 * being written. `restore` puts the box back exactly as it was at sending, where nothing has been
 * written since.
 */
export async function putBack(
  drafts: Drafts,
  act: (name: string, input: unknown) => Promise<void>,
  c: Conversation,
  message: Message,
  restore?: () => void,
): Promise<boolean> {
  const fresh = isNew(c, message);
  const get = (key: string) => drafts.get(key);
  const now = replyTo(c, get);
  const edit = now.edited === now.written ? undefined : now.edited;
  const own = now.ownKey;
  /** What the user has written since. */
  const since = together(edit, now.own)?.trim();
  if (fresh && FORM.some((key) => drafts.get(key)?.trim())) return false;
  const discard = acts.discard(message.id);
  await act(discard.name, discard.input);

  if (restore && (fresh || !since)) restore();
  else if (fresh) {
    const values = [message.to.map((p) => p.address).join(', '), c.subject, message.text];
    FORM.forEach((key, i) => {
      drafts.set(key, values[i]);
    });
  } else {
    drafts.set(own, together(message.text, since));
    drafts.set(now.aiKey, undefined);
    drafts.set(now.choiceKey, KEEP_OWN);
  }
  if (!fresh) drafts.set(`mail:replying:${c.id}`, 'yes');
  return true;
}

/** Whether there is nothing left to take back: the mail is no longer waiting. */
export async function spent(
  query: (name: string, input: unknown) => Promise<unknown>,
  token: string,
  conversation?: string,
): Promise<boolean> {
  const id = sentBy(token);
  try {
    const c = (await query('conversation', { id: conversation ?? id })) as Conversation;
    return !c.messages.some((m) => m.id === id && m.delivery.state === 'waiting');
  } catch (error) {
    if (error instanceof ApiError && error.code === 'not_found') return true;
    throw error;
  }
}

/** After the toast's Undo: the mail is held, so edit it by itself. */
export async function undone(after: Undone, conversation?: string): Promise<boolean> {
  const id = sentBy(after.token);
  let c: Conversation | null = null;
  try {
    c = (await after.query('conversation', { id: conversation ?? id })) as Conversation;
  } catch (error) {
    if (!(error instanceof ApiError) || error.code !== 'not_found') throw error;
  }
  const held = c?.messages.find((m) => m.id === id && m.delivery.state === 'held');
  // No held copy: it was taken back already and dealt with, here or elsewhere. Putting the words
  // back now would have them twice.
  if (!c || !held) return false;
  return putBack(after.drafts, after.act, c, held, after.restore);
}
