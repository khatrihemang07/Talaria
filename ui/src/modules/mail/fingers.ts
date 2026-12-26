/** Whether a finger is on the screen, for what must not move under it. */

let down = 0;
const waiting = new Set<() => void>();

function count(event: Event) {
  down = (event as TouchEvent).touches.length;
  if (down) return;
  for (const run of [...waiting]) {
    waiting.delete(run);
    run();
  }
}
for (const type of ['touchstart', 'touchend', 'touchcancel'])
  window.addEventListener(type, count, { capture: true, passive: true });

/** Run now, or when the last finger lifts. Returns a function that calls it off. */
export function whenLifted(run: () => void): () => void {
  if (!down) run();
  else waiting.add(run);
  return () => void waiting.delete(run);
}
