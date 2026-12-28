/** Zooms the picture inside a scrolling box, keeping what is under the fingers under them. */

const MOST = 5;
/** What a double tap zooms to. */
const CLOSE = 2.5;
/** A second tap this soon and this near the first makes a double tap. */
const SOON = 300;
const NEAR = 32;

type At = { x: number; y: number };

export function pinch(box: HTMLElement, initial = 1) {
  let scale = initial;
  const first = box.querySelector('img');
  if (first && initial > 1) first.style.width = `${initial * 100}%`;
  let apart = 0;
  let down: (At & { moved: boolean }) | null = null;
  let tapped: (At & { time: number }) | null = null;

  function zoom(next: number, at: At) {
    const picture = box.querySelector('img');
    const to = Math.min(MOST, Math.max(1, next));
    if (!picture || to === scale) return;
    const edge = box.getBoundingClientRect();
    const before = picture.getBoundingClientRect();
    // The point of the picture under the fingers, as a part of its size.
    const x = (at.x - before.left) / (before.width || 1);
    const y = (at.y - before.top) / (before.height || 1);
    scale = to;
    picture.style.width = `${to * 100}%`;
    const after = picture.getBoundingClientRect();
    box.scrollLeft += after.left - edge.left + x * after.width - (at.x - edge.left);
    box.scrollTop += after.top - edge.top + y * after.height - (at.y - edge.top);
  }

  const spread = (a: Touch, b: Touch) => Math.hypot(a.clientX - b.clientX, a.clientY - b.clientY);

  function start(e: TouchEvent) {
    const [a, b] = [e.touches[0], e.touches[1]];
    if (a && b) {
      apart = spread(a, b);
      down = null;
      tapped = null;
    } else if (a) down = { x: a.clientX, y: a.clientY, moved: false };
  }
  function move(e: TouchEvent) {
    const [a, b] = [e.touches[0], e.touches[1]];
    if (a && b) {
      if (e.cancelable) e.preventDefault();
      const now = spread(a, b);
      if (apart)
        zoom(scale * (now / apart), {
          x: (a.clientX + b.clientX) / 2,
          y: (a.clientY + b.clientY) / 2,
        });
      apart = now;
    } else if (a && down && Math.hypot(a.clientX - down.x, a.clientY - down.y) > 10)
      down.moved = true;
  }
  function end(e: TouchEvent) {
    if (e.touches.length < 2) apart = 0;
    if (e.touches.length || !down || down.moved) return;
    const tap = { x: down.x, y: down.y, time: e.timeStamp };
    down = null;
    if (
      tapped &&
      tap.time - tapped.time < SOON &&
      Math.hypot(tap.x - tapped.x, tap.y - tapped.y) < NEAR
    ) {
      tapped = null;
      zoom(scale > 1 ? 1 : CLOSE, tap);
    } else tapped = tap;
  }

  box.addEventListener('touchstart', start, { passive: true });
  box.addEventListener('touchmove', move, { passive: false });
  box.addEventListener('touchend', end);
  return {
    destroy() {
      box.removeEventListener('touchstart', start);
      box.removeEventListener('touchmove', move);
      box.removeEventListener('touchend', end);
    },
  };
}
