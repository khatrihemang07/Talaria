/** Where a row goes when it is moved among the rows that may be reordered. */
import type { ApplyRow } from './types';

/** Ready jobs the user stopped keep their place: they have "Start again" instead of arrows. */
export const movable = (row: ApplyRow) =>
  (row.stage === 'ready' && !row.again) || (row.stage === 'queued' && row.state === 'queued');

/**
 * Where the engine is to put `id` to be at place `to` among `peers`: first, or after a row in front
 * of it. Never "to the end", which in a list only partly loaded is further than any row shown.
 */
export function placeFor(peers: ApplyRow[], id: string, to: number) {
  const ahead = peers.filter((r) => r.id !== id)[to - 1];
  return ahead ? { after: ahead.id } : { first: true };
}
