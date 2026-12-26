import type { Conversation, Tone } from './adapter';
import type { MailPerson } from './types';

/** The user's words stay in front whatever AI writes. */
export const KEEP_OWN = 'keep';

/** Two texts of the user's in one, so that neither goes. */
export function together(first: string | undefined, second: string | undefined) {
  if (!first?.trim()) return second ?? first;
  if (!second?.trim() || second === first) return first;
  return `${first}\n\n${second}`;
}

/**
 * The reply as it stands. The user's own words and what AI wrote are kept apart, so neither ever
 * replaces the other: only which of the two is shown, edited and sent changes. An edit of a reply
 * AI has since written over is the user's own words, and stays in the box.
 */
export function replyTo(c: Conversation, get: (key: string) => string | undefined, usual?: string) {
  const ai = c.written;
  const number = ai ? String(ai.number) : '';
  const ownKey = `mail:${c.id}`;
  const toneKey = `mail:tone:${c.id}`;
  /** `KEEP_OWN`, or the number of the AI reply the user turned down for their own words. */
  const choiceKey = `mail:own:${c.id}`;
  /** The user's edit of an AI reply, and which reply that was. */
  const aiKey = `mail:ai:${c.id}`;
  const ofKey = `mail:aiof:${c.id}`;
  const askKey = `mail:ask:${c.id}`;
  const allKey = `mail:all:${c.id}`;
  const tone = (get(toneKey) ?? ai?.tone ?? usual ?? 'neutral') as Tone;
  const current = !!ai && get(ofKey) === number;
  const edited = current ? get(aiKey) : undefined;
  const stale = current ? undefined : get(aiKey);
  const own = together(stale, get(ownKey));
  const choice = get(choiceKey);
  const byAi = !!ai && stale === undefined && choice !== KEEP_OWN && choice !== number;
  /** Reply to all is offered only when it reaches someone else. */
  const addresses = (people: MailPerson[]) =>
    people
      .map((p) => p.address.toLowerCase())
      .sort()
      .join();
  const canAll = addresses(c.replyAll) !== addresses(c.replyTo);
  const all = canAll && get(allKey) === 'yes';
  /** Where replies are asked for, when that is not where the mail came from. */
  const sender = c.messages
    .filter((m) => !m.mine)
    .at(-1)
    ?.from.address.toLowerCase();
  const elsewhere = sender
    ? c.replyTo.map((p) => p.address).filter((a) => a.toLowerCase() !== sender)
    : [];
  return {
    elsewhere,
    tone,
    byAi,
    own,
    edited,
    stale,
    number,
    written: ai?.text,
    canAll,
    all,
    to: all ? c.replyAll : c.replyTo,
    ask: get(askKey) ?? '',
    text: byAi ? (edited ?? ai.text) : (own ?? ''),
    ownKey,
    toneKey,
    choiceKey,
    aiKey,
    ofKey,
    askKey,
    allKey,
    keys: [ownKey, toneKey, choiceKey, aiKey, ofKey, askKey, allKey],
  };
}

type Reply = ReturnType<typeof replyTo>;
type Put = (key: string, value: string | undefined) => void;

/** An edit of an earlier AI reply becomes the user's own words for good. */
function settle(reply: Reply, set: Put) {
  if (reply.stale === undefined) return;
  set(reply.ownKey, reply.own);
  set(reply.aiKey, undefined);
}

/** What was typed into the box. */
export function typed(reply: Reply, value: string, busy: boolean, set: Put) {
  // Whoever types while a reply is written keeps the field; the reply is offered beside it.
  if (reply.byAi && !(busy && reply.own === undefined)) {
    set(reply.aiKey, value);
    set(reply.ofKey, reply.number);
    return;
  }
  set(reply.ownKey, value);
  if (reply.byAi || reply.stale !== undefined) set(reply.aiKey, undefined);
  if (busy) set(reply.choiceKey, KEEP_OWN);
}

/** Before AI is asked again: what the user wrote or edited is put where the answer cannot go. */
export function beforeWriting(reply: Reply, choice: string | undefined, set: Put) {
  settle(reply, set);
  const edit = reply.edited === reply.written ? undefined : reply.edited;
  if (edit !== undefined) {
    set(reply.ownKey, together(edit, reply.own));
    set(reply.aiKey, undefined);
    // It stays in the box until the answer comes.
    set(reply.choiceKey, reply.number);
  } else if (choice === KEEP_OWN) set(reply.choiceKey, undefined);
}

/** Between the user's words and AI's. */
export function swap(reply: Reply, set: Put) {
  settle(reply, set);
  set(reply.choiceKey, reply.byAi ? reply.number : undefined);
}
