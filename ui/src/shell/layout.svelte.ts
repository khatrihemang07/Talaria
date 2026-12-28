/**
 * The one place that decides what a phone is. A width alone cannot: a phone on its side is as wide
 * as a tablet. All else asks `app.mode`, and the style sheets `body.is-phone` and `body.is-side`.
 */
import { App, type Mode } from './store.svelte';

/** A touch screen whose short side is under this is a phone's; a tablet starts here. */
const PHONE_SIDE = 600;
/** A phone as wide as this is on its side: none is held upright so wide. */
const ON_ITS_SIDE = 560;

/**
 * A phone, however it is held: by the short side of the screen itself, which neither a keyboard nor
 * a browser's bar changes, and by a finger being its pointer, so that a small window on a computer
 * is not one. Never by the platform's name. A screen that does not say its size is not one.
 */
export function isHandheld(win: Window): boolean {
  const short = Math.min(win.screen.width, win.screen.height);
  return short > 0 && short < PHONE_SIDE && !!win.matchMedia?.('(pointer: coarse)').matches;
}

/** Asked of the shell's app; an app laid out by width alone is never on its side. */
export const sideways = (app: App) => app instanceof LaidOut && app.sideways;

/** The shell's app, which is laid out by the device as well as the width. */
export class LaidOut extends App {
  handheld = $state(false);

  override get mode(): Mode {
    return this.handheld ? 'phone' : super.mode;
  }

  /** A phone on its side, where everything that stays is kept low. */
  get sideways(): boolean {
    return this.mode === 'phone' && this.handheld && this.width >= ON_ITS_SIDE;
  }
}
