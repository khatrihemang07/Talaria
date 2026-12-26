import type { Conversation, Tone } from './adapter';
import type { MailPerson } from './types';

/** The user's words stay in front whatever AI writes. */
export const KEEP_OWN = 'keep';

/**
 * The reply as it stands. The user's own words and what AI wrote are kept apart, so neither ever
 * replaces the other: only which of the two is shown, edited and sent changes.
 */
export function replyTo(c: Conversation, get: (key: string) => string | undefined, usual?: string) {
  const ai = c.written;
  const ownKey = `mail:${c.id}`;
  const toneKey = `mail:tone:${c.id}`;
  /** `KEEP_OWN`, or the number of the AI reply the user turned down for their own words. */
  const choiceKey = `mail:own:${c.id}`;
  const aiKey = `mail:ai:${c.id}:${ai?.number ?? 0}`;
  const askKey = `mail:ask:${c.id}`;
  const allKey = `mail:all:${c.id}`;
  const tone = (get(toneKey) ?? ai?.tone ?? usual ?? 'neutral') as Tone;
  const own = get(ownKey);
  const choice = get(choiceKey);
  const byAi = !!ai && choice !== KEEP_OWN && choice !== String(ai.number);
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
    canAll,
    all,
    to: all ? c.replyAll : c.replyTo,
    ask: get(askKey) ?? '',
    /** The user's edit of the AI reply. */
    edited: get(aiKey),
    text: byAi ? (get(aiKey) ?? ai.text) : (own ?? ''),
    /** Where typing goes. */
    key: byAi ? aiKey : ownKey,
    ownKey,
    toneKey,
    choiceKey,
    askKey,
    allKey,
    keys: [ownKey, toneKey, choiceKey, aiKey, askKey, allKey],
  };
}
