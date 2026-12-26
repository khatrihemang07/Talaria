import type { Message, Tone } from './adapter';

/** The user's words stay in front whatever AI writes. */
export const KEEP_OWN = 'keep';

/**
 * The reply as it stands. The user's own words and what AI wrote are kept apart, so neither ever
 * replaces the other: only which of the two is shown, edited and sent changes.
 */
export function replyTo(m: Message, get: (key: string) => string | undefined) {
  const ai = m.written;
  const ownKey = `mail:${m.id}`;
  const toneKey = `mail:tone:${m.id}`;
  /** `KEEP_OWN`, or the number of the AI reply the user turned down for their own words. */
  const choiceKey = `mail:own:${m.id}`;
  const aiKey = `mail:ai:${m.id}:${ai?.number ?? 0}`;
  const tone = (get(toneKey) as Tone | undefined) ?? ai?.tone ?? m.draft?.tone ?? 'neutral';
  const own = get(ownKey);
  const choice = get(choiceKey);
  const byAi = !!ai && choice !== KEEP_OWN && choice !== String(ai.number);
  return {
    tone,
    byAi,
    own,
    /** The user's edit of the AI reply. */
    edited: get(aiKey),
    text: byAi ? (get(aiKey) ?? ai.text) : (own ?? m.draft?.[tone] ?? ''),
    /** Where typing goes. */
    key: byAi ? aiKey : ownKey,
    ownKey,
    toneKey,
    choiceKey,
    keys: [ownKey, toneKey, choiceKey, aiKey],
  };
}
