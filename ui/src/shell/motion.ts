/** How dialogs come and go. Svelte transitions, chosen by how a dialog looks on this device. */
import { heldAt } from './sheet';
import { unfoldClip } from './unfold';

/**
 * - `centre`: a dialog in the middle, which fades in by CSS and out here on touch screens.
 * - `unfold`: search on a wide screen, out of its button.
 * - `sheet`: up from the bottom. `push`: in from the right. `page`: the whole screen, in place.
 */
export type Look = 'centre' | 'still' | 'unfold' | 'sheet' | 'push' | 'page';

type Options = { look: Look; from?: DOMRect | null };

const decelerate = (t: number) => 1 - (1 - t) ** 3;
/** Whether the device asks for less movement. */
export const calm = () => window.matchMedia?.('(prefers-reduced-motion: reduce)').matches ?? false;
const ARRIVES: Record<Look, number> = {
  centre: 0,
  still: 0,
  unfold: 220,
  sheet: 280,
  push: 280,
  page: 180,
};
/** Whether a look moves by itself, rather than by the fade every dialog has in CSS. */
export const moves = (look: Look) => ARRIVES[look] > 0;
const NONE = { duration: 0 };

function styles(node: HTMLElement, { look, from }: Options): ((t: number) => string) | null {
  if (look === 'unfold' && from) {
    const box = { width: node.offsetWidth, height: node.offsetHeight };
    return (t) =>
      `clip-path: ${unfoldClip(t, from, box)}; opacity: ${Math.min(1, t * 5).toFixed(2)}`;
  }
  if (look === 'sheet') {
    // It leaves from wherever the finger let go of it.
    const held = heldAt(node).offset;
    const all = node.offsetHeight + 24;
    return (t) => `transform: translateY(${(held + (all - held) * (1 - t)).toFixed(1)}px)`;
  }
  if (look === 'push') return (t) => `transform: translateX(${((1 - t) * 100).toFixed(2)}%)`;
  if (look === 'page')
    return (t) => `opacity: ${t.toFixed(3)}; transform: translateY(${((1 - t) * 14).toFixed(1)}px)`;
  return null;
}

export function arrive(node: HTMLElement, options: Options) {
  const css = calm() ? null : styles(node, options);
  if (!css) return NONE;
  return { duration: ARRIVES[options.look], easing: decelerate, css };
}

export function depart(node: HTMLElement, options: Options) {
  if (calm() || options.look === 'still') return NONE;
  if (options.look === 'centre') return { duration: 120, css: (t: number) => `opacity: ${t}` };
  const css = styles(node, options);
  if (!css) return NONE;
  if (options.look !== 'sheet') return { duration: 180, easing: decelerate, css };
  // A flick carries on at the speed it was thrown.
  const { offset, speed } = heldAt(node);
  const left = node.offsetHeight - offset;
  const duration = speed > 0 ? Math.min(220, Math.max(110, left / speed)) : 220;
  return { duration, easing: decelerate, css };
}

/** The dimming behind, from however dim it is now. */
export function lift(node: HTMLElement, { look }: Options) {
  if (calm() || look === 'still') return NONE;
  const now = Number.parseFloat(node.style.opacity || '1');
  return { duration: 180, css: (t: number) => `opacity: ${(now * t).toFixed(3)}` };
}
