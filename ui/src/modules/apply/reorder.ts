/** Where a row goes when it is moved among the rows that may be reordered. */
import type { ApplyRow } from './types';

/** Ready jobs the user stopped keep their place: they have "Start again" instead of arrows. */
export const movable = (row: ApplyRow) =>
  (row.stage === 'ready' && !row.again) || (row.stage === 'queued' && row.state === 'queued');

/** `before` for the engine after moving `id` to place `to` among `peers`; null is the end. */
export function beforeFor(peers: ApplyRow[], id: string, to: number): string | null {
  return peers.filter((r) => r.id !== id)[to]?.id ?? null;
}
