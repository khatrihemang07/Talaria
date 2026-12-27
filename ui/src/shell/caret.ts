/** Keeps the line being typed above the sheet's footer and the keyboard. */

/** Room left between the caret line and the edge of what can be seen. */
const MARGIN = 12;

/** How far to scroll so that the span from `top` to `bottom` sits inside `view`. */
export function revealDelta(
  caret: { top: number; bottom: number },
  view: { top: number; bottom: number },
): number {
  if (caret.bottom + MARGIN > view.bottom) return caret.bottom + MARGIN - view.bottom;
  if (caret.top - MARGIN < view.top) return caret.top - MARGIN - view.top;
  return 0;
}

export function scrollerOf(node: Element): HTMLElement | null {
  for (let el = node.parentElement; el; el = el.parentElement) {
    if (/auto|scroll/.test(getComputedStyle(el).overflowY)) return el;
  }
  return null;
}

const COPIED = [
  'boxSizing',
  'width',
  'paddingTop',
  'paddingRight',
  'paddingBottom',
  'paddingLeft',
  'borderTopWidth',
  'borderRightWidth',
  'borderBottomWidth',
  'borderLeftWidth',
  'fontFamily',
  'fontSize',
  'fontWeight',
  'letterSpacing',
  'lineHeight',
  'textIndent',
  'wordSpacing',
  'overflowWrap',
  'wordBreak',
] as const;

/** A textarea does not say where its caret is, so lay the same text out beside it and measure. */
function caretOffset(field: HTMLTextAreaElement): { top: number; height: number } {
  const style = getComputedStyle(field);
  const mirror = document.createElement('div');
  for (const key of COPIED) mirror.style[key] = style[key];
  Object.assign(mirror.style, {
    position: 'absolute',
    visibility: 'hidden',
    whiteSpace: 'pre-wrap',
    top: '0',
    left: '-9999px',
  });
  mirror.textContent = field.value.slice(0, field.selectionEnd);
  const marker = document.createElement('span');
  marker.textContent = '\u200b';
  mirror.append(marker);
  document.body.append(mirror);
  const height = marker.offsetHeight || Number.parseFloat(style.lineHeight) || 24;
  const top = marker.offsetTop;
  mirror.remove();
  return { top, height };
}

export function keepCaretVisible(field: HTMLTextAreaElement) {
  if (document.activeElement !== field) return;
  const scroller = scrollerOf(field);
  if (!scroller) return;
  const view = scroller.getBoundingClientRect();
  // The whole field, and the button beside it, where there is room for them; else the line typed.
  const whole = (field.closest('.compose') ?? field).getBoundingClientRect();
  if (whole.bottom - whole.top + 2 * MARGIN <= view.bottom - view.top) {
    scroller.scrollTop += revealDelta(whole, view);
    return;
  }
  const caret = caretOffset(field);
  const top = field.getBoundingClientRect().top + caret.top;
  scroller.scrollTop += revealDelta({ top, bottom: top + caret.height }, view);
}
