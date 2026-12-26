/** Search opens out of its own button and folds back into it. */

type Rect = { width: number; height: number };

/** Room for the dialog's shadow, which clipping would otherwise cut off. */
const SHADOW = 104;

/** What is shown at `t`, from the button (0) to the whole box (1); both share their top right corner. */
export function unfoldClip(t: number, button: Rect, box: Rect): string {
  const out = -SHADOW * t;
  const left = (box.width - button.width) * (1 - t) + out;
  const bottom = (box.height - button.height) * (1 - t) + out;
  const round = 8 + 8 * t;
  return `inset(${[out, out, bottom, left].map((v) => `${v.toFixed(1)}px`).join(' ')} round ${round.toFixed(1)}px)`;
}
