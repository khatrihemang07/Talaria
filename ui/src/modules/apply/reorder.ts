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

/** A box as it lies on the screen. */
type Span = { top: number; bottom: number };

/**
 * The place a row dragged by `by` pixels would take: its leading edge passes a row at that row's
 * middle. So half a row is enough either way, wherever on the row its handle is.
 */
export function dropPlace(dragged: Span, by: number, others: Span[]) {
  const edge = (by < 0 ? dragged.top : dragged.bottom) + by;
  return others.filter((r) => edge > (r.top + r.bottom) / 2).length;
}
