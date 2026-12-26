/** An Activity entry in words. */
import type { ActivityEntry } from '../lib/client/bindings';

const STATES = { done: '', failed: 'Failed', unconfirmed: 'Not confirmed', started: 'In progress' };

/** The line under an entry's title. What went wrong or was taken back comes first. */
export function entryLine(a: ActivityEntry): string {
  return [
    a.undoneAt ? `Undone at ${a.undoneAt.slice(11, 16)}` : STATES[a.state],
    a.detail,
    a.here ? '' : `from ${a.device}`,
    a.count > 1 ? `${a.count} times` : '',
  ]
    .filter(Boolean)
    .join(' · ');
}
