/**
 * What was pressed may go with what it did. The focus then moves to the control that took its
 * place, or the nearest one, however long the change takes to show.
 */
const CONTROLS = 'button, input:not([type="file"]), textarea, select, summary';
const PATIENCE = 60_000;

const usable = (e: HTMLElement) =>
  e.isConnected && !e.matches(':disabled') && !e.closest('[hidden], [inert]');

/** Call before a change, and what it returns once the change is made. */
export function keepNear(from: HTMLElement | null) {
  if (!from || from === document.body || from.matches('[role="dialog"]')) return;
  const root = from.closest<HTMLElement>('[role="dialog"]') ?? document.body;
  // A field brought to a finger brings the keyboard with it, which nobody asked for.
  const typed = from.matches('input, textarea');
  const controls = (within: Element) =>
    [...within.querySelectorAll<HTMLElement>(CONTROLS)].filter(
      (e) =>
        usable(e) &&
        (typed || !document.documentElement.dataset.touched || !e.matches('input, textarea')),
    );
  const places: [Element, number][] = [];
  for (let at = from.parentElement; at && at !== document.body; at = at.parentElement) {
    places.push([at, controls(at).indexOf(from)]);
    if (at === root) break;
  }

  function look() {
    const now = document.activeElement;
    // The user has gone somewhere else.
    if (now !== document.body && now !== root && now !== from) return stop();
    if (usable(from!)) {
      if (now !== from) from!.focus({ preventScroll: true });
      return;
    }
    for (const [at, index] of places) {
      if (!at.isConnected) continue;
      const near = controls(at);
      const to = near[Math.min(Math.max(index, 0), near.length - 1)];
      if (!to) continue;
      to.focus({ preventScroll: true });
      return stop();
    }
  }
  const watching = new MutationObserver(look);
  let timer: ReturnType<typeof setTimeout> | undefined;
  function stop() {
    watching.disconnect();
    clearTimeout(timer);
  }
  // While the change is under way everything is off, which says nothing about where to go.
  return () => {
    timer = setTimeout(stop, PATIENCE);
    watching.observe(root, {
      subtree: true,
      childList: true,
      attributes: true,
      attributeFilter: ['disabled', 'hidden'],
    });
    look();
  };
}
