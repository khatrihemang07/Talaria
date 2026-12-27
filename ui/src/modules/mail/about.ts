/** What a panel says of one item, from its row and from what was read of it. All of it is text. */
import type { Conversation, Item } from './adapter';
import { factsOf, stateTone, without } from './format';

/** `read`: whether AI reads new mail. */
export function aboutOf(id: string, item: Item | undefined, c: Conversation | null, read = true) {
  const record = c?.record ?? null;
  const thing = c?.thing ?? null;
  const done = record?.done ?? item?.done ?? false;
  const dropped = record?.dropped ?? item?.dropped ?? false;
  const open = !done && !dropped && !record?.ignored && !item?.ignored;
  const need = open ? (item?.need ?? record?.need ?? null) : null;
  const big = item?.big ?? null;
  const headline = record?.headline || item?.headline || c?.subject || '';
  const detail = record?.detail || item?.detail || '';
  const shown = [headline, detail, big?.big ?? '', big?.over ?? '', big?.under ?? ''].filter(
    Boolean,
  );
  const state = thing?.state ?? record?.state ?? item?.state ?? '';
  const tone = stateTone({ state, need });
  const summary = record ? without(record.summary, shown) : '';
  return {
    id,
    headline,
    detail,
    need,
    big,
    done: done && !need,
    dropped: dropped && !need,
    reason: record?.reason ?? '',
    state,
    tone,
    steps: thing?.steps.length ? thing.steps : (item?.steps ?? []),
    summary,
    // A thing's facts are of all its mails; an order's card shows its own already.
    facts: factsOf(
      item?.facts.length && !item.place?.startsWith('shopping/')
        ? item.facts
        : (record?.facts ?? []),
      [
        ...shown,
        summary,
        ...(item?.place?.startsWith('shopping/') ? item.facts.map((f) => f[1]) : []),
      ],
    ),
    /** What may be asked that the mail answers, less what already was. */
    questions: (record?.questions ?? [])
      .filter((q) => !record?.said.some((s) => s.text === q))
      .slice(0, 3),
    said: record?.said ?? [],
    asking: record?.asking ?? { state: 'idle' as const },
    offerIgnore: record?.offerIgnore ?? null,
    ignored: record?.ignored ?? false,
    withheld:
      // One the user moved there may have been read before.
      (item?.place === 'accounts/codes' || record?.place === 'accounts/codes') &&
      record?.how !== 'user'
        ? 'Not sent to AI: it holds a code.'
        : record?.keptFromAi
          ? // A summary is AI's: it read this mail before the sender was kept from it.
            `${record.summary ? 'From now on not' : 'Not'} sent to AI: you keep this sender away from it.`
          : '',
    /** Without AI there is no summary, so the mail's own first words stand in. */
    begins: c && !read && !record?.summary ? (c.messages[0]?.snippet ?? '') : '',
    /** A sign-in that may not have been the user's. */
    signin: !!need && (item?.place ?? record?.place) === 'accounts/signins',
    decide: !!need || (thing?.kind === 'application' && !done && !dropped && tone !== 'bad'),
    /** Whether there is anything to say beyond the mail itself. */
    any: !!record || !!item?.big || !!item?.need || !!item?.steps || !!item?.facts.length,
  };
}

export type About = ReturnType<typeof aboutOf>;
