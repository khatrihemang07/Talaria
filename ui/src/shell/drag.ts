/** What a finger dragged across a sheet means. Pixels and milliseconds. */

/** Less than this and it may still be a press. */
const SLOP = 8;
/** Faster than this is a flick. */
const FLICK = 0.5;
/** The share of the sheet past which letting go closes it or turns the page. */
export const PAST = 0.33;
const RECENT = 90;

export type Claim = 'close' | 'page' | 'leave';

/** Decided once, at the first real movement; null while it is too early to tell. */
export function claim(move: {
  dx: number;
  dy: number;
  /** Nothing under the finger could scroll up instead. */
  atTop: boolean;
  typing: boolean;
  paged: boolean;
}): Claim | null {
  const { dx, dy } = move;
  if (Math.hypot(dx, dy) < SLOP) return null;
  if (move.typing) return 'leave';
  if (Math.abs(dx) > Math.abs(dy) * 1.2) return move.paged ? 'page' : 'leave';
  return dy > 0 && move.atTop ? 'close' : 'leave';
}

export function closes(end: { distance: number; speed: number; height: number }): boolean {
  if (end.speed < -0.2) return false;
  return end.speed > FLICK || end.distance > end.height * PAST;
}

/** Which way the page turns: 1 for the next, -1 for the one before, 0 to stay. */
export function turns(end: { distance: number; speed: number; width: number }): -1 | 0 | 1 {
  const { distance, speed: v } = end;
  // Going back the way it came.
  if (Math.abs(v) > 0.2 && Math.sign(v) !== Math.sign(distance)) return 0;
  if (Math.abs(v) <= FLICK && Math.abs(distance) <= end.width * PAST) return 0;
  return distance < 0 ? 1 : -1;
}

export type Point = { time: number; at: number };

export function speed(trail: Point[], now: number): number {
  const last = trail.at(-1);
  if (!last || now - last.time > RECENT) return 0;
  const first = trail.find((p) => last.time - p.time <= RECENT);
  if (!first || first.time === last.time) return 0;
  return (last.at - first.at) / (last.time - first.time);
}
