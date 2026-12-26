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
 * Puts a held mail's words back in its box and then discards the held copy. False, with nothing
 * changed, if another new mail is being written. The box is filled first, in one go with reading
 * it, so nothing typed meanwhile is lost and a discard whose answer never comes loses nothing. A
 * copy that stays after all is known by its words already being in the box. Where the two cannot
 * both be had, twice is the lesser fault. `restore` puts the box back exactly as it was at sending,
 * where nothing has been written since.
 */
export async function putBack(
  drafts: Drafts,
  act: (name: string, input: unknown) => Promise<void>,
  c: Conversation,
  message: Message,
  restore?: () => void,
): Promise<boolean> {
  if (!fill(drafts, c, message, restore)) return false;
  const discard = acts.discard(message.id);
  await act(discard.name, discard.input);
  return true;
}

/** Whether these words stand in the box as paragraphs of their own, not inside other words. */
function stands(words: string, box: string | undefined): boolean {
  return !!words.trim() && `\n${box ?? ''}\n`.includes(`\n${words}\n`);
}

function fill(drafts: Drafts, c: Conversation, message: Message, restore?: () => void) {
  const get = (key: string) => drafts.get(key);
  if (isNew(c, message)) {
    const values = [message.to.map((p) => p.address).join(', '), c.subject, message.text];
    if (FORM.some((key) => get(key)?.trim())) {
      // Already there from an earlier try, perhaps added to since. Another mail that happens to
      // say the same is not this one.
      const [to, subject] = FORM.map((key) => (get(key) ?? '').trim());
      return (
        to === values[0] && subject === c.subject.trim() && stands(message.text, get(FORM[2]!))
      );
    }
    if (restore) restore();
    else
      FORM.forEach((key, i) => {
        drafts.set(key, values[i]);
      });
    return true;
  }
  const now = replyTo(c, get);
  const edit = now.edited === now.written ? undefined : now.edited;
  /** What the user has written since. */
  const since = together(edit, now.own);
  if (restore && !since?.trim()) restore();
  else {
    const there = stands(message.text, since);
    drafts.set(now.ownKey, there ? since : together(message.text, since));
    drafts.set(now.aiKey, undefined);
    drafts.set(now.choiceKey, KEEP_OWN);
  }
  drafts.set(`mail:replying:${c.id}`, 'yes');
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
