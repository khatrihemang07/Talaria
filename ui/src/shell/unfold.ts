/** Search opens out of its own button and folds back into it. */

type Rect = { width: number; height: number };

/** Room for the dialog's shadow, which clipping would otherwise cut off. */
const SHADOW = 104;
const EASE = (t: number) => 1 - (1 - t) ** 3;

/** What is shown at `t`, from the button (0) to the whole box (1); both share their top right corner. */
export function unfoldClip(t: number, button: Rect, box: Rect): string {
  const out = -SHADOW * t;
  const left = (box.width - button.width) * (1 - t) + out;
  const bottom = (box.height - button.height) * (1 - t) + out;
  const round = 8 + 8 * t;
  return `inset(${[out, out, bottom, left].map((v) => `${v.toFixed(1)}px`).join(' ')} round ${round.toFixed(1)}px)`;
}

const still = () => window.matchMedia?.('(prefers-reduced-motion: reduce)').matches ?? false;

/** A Svelte transition. Without a button to come from it does nothing. */
export function unfold(node: HTMLElement, { from, ms }: { from: Rect | null; ms: number }) {
  if (!from || still()) return { duration: 0 };
  const box = { width: node.offsetWidth, height: node.offsetHeight };
  return {
    duration: ms,
    easing: EASE,
    css: (t: number) =>
      `clip-path: ${unfoldClip(t, from, box)}; opacity: ${Math.min(1, t * 5).toFixed(2)}`,
  };
}

export function dim(_node: HTMLElement, { on, ms }: { on: boolean; ms: number }) {
  return { duration: on && !still() ? ms : 0, css: (t: number) => `opacity: ${t}` };
}
