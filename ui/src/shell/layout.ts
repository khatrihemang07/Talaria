/**
 * What a phone is, which a width alone cannot say: a phone on its side is as wide as a tablet. The
 * app goes by this; all else asks `app.mode` and `app.sideways`, and the style sheets
 * `body.is-phone` and `body.is-side`.
 */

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

/** A window this wide on a phone is a phone on its side. */
export const onItsSide = (width: number) => width >= ON_ITS_SIDE;
