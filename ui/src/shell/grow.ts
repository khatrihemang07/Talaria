import { tick } from 'svelte';
import { keepCaretVisible, scrollerOf } from './caret';

/** A textarea as tall as what is in it, with the caret kept in sight as it grows. */
export function grow(node: HTMLTextAreaElement, _value?: string) {
  const resize = () => {
    const scroller = scrollerOf(node);
    const at = scroller?.scrollTop ?? 0;
    // Measuring shrinks the field for a moment, which must not move the page.
    node.style.height = 'auto';
    node.style.height = `${node.scrollHeight + 2}px`;
    if (scroller) scroller.scrollTop = at;
    keepCaretVisible(node);
  };
  const follow = () => keepCaretVisible(node);
  // After the browser has moved the caret and laid out.
  const soon = () => setTimeout(follow);
  resize();

  const events = ['keyup', 'click', 'focus', 'paste', 'cut'] as const;
  node.addEventListener('input', resize);
  for (const name of events) node.addEventListener(name, soon);
  // The keyboard opening or the window turning changes the room there is.
  window.addEventListener('resize', soon);
  window.visualViewport?.addEventListener('resize', soon);
  const scroller = scrollerOf(node);
  const room = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(follow);
  if (scroller) room?.observe(scroller);

  return {
    update(value?: string) {
      // The new text may not be in the field yet, and it is the text that is measured.
      if (value === undefined || value === node.value) resize();
      else void tick().then(resize);
    },
    destroy() {
      node.removeEventListener('input', resize);
      for (const name of events) node.removeEventListener(name, soon);
      window.removeEventListener('resize', soon);
      window.visualViewport?.removeEventListener('resize', soon);
      room?.disconnect();
    },
  };
}
