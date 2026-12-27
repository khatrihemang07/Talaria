/**
 * What was pressed may go with what it did. The focus then moves to the nearest control that only
 * leads somewhere, a field, a heading or a row's own opener, never to a button that changes
 * something: the next Return would run it. It waits however long the change takes to show.
 */
const HARMLESS =
  'input:not([type="file"]), textarea, select, summary, [data-opener], [data-edit], [data-heading]';
const PATIENCE = 60_000;

const usable = (e: HTMLElement) =>
  e.isConnected && !e.matches(':disabled') && !e.closest('[hidden], [inert]');

/**
 * Call before a change, and what it returns once the change is made. `prefer` names where to go
 * when the pressed button has gone; it is asked again until it has an answer.
 */
export function keepNear(from: HTMLElement | null, prefer?: () => HTMLElement | null | undefined) {
  if (!from || from === document.body || from.matches('[role="dialog"]')) return;
  const root = from.closest<HTMLElement>('[role="dialog"]') ?? document.body;
  // A field brought to a finger brings the keyboard with it, which nobody asked for.
  const typed = from.matches('input, textarea');
  const fits = (e: HTMLElement) =>
    usable(e) &&
    (typed || !document.documentElement.dataset.touched || !e.matches('input, textarea'));
  const controls = (within: Element) =>
    [...within.querySelectorAll<HTMLElement>(HARMLESS)].filter(fits);
  // At each level, how many come before the part that holds what was pressed.
  const places: [Element, number][] = [];
  for (
    let child: Element = from;
    child !== root && child.parentElement;
    child = child.parentElement
  ) {
    const at = child.parentElement;
    if (at === document.body) break;
    const before = controls(at).filter(
      (c) => child.compareDocumentPosition(c) === Node.DOCUMENT_POSITION_PRECEDING,
    );
    places.push([at, before.length]);
  }

  function look() {
    const now = document.activeElement;
    // The user has gone somewhere else.
    if (now !== document.body && now !== root && now !== from) return stop();
    if (usable(from!)) {
      if (now !== from) from!.focus({ preventScroll: true });
      return;
    }
    if (prefer) {
      const to = prefer();
      if (!to || !usable(to)) return;
      to.focus({ preventScroll: true });
      return stop();
    }
    for (const [at, index] of places) {
      if (!at.isConnected) continue;
      const near = controls(at);
      const to = near[Math.min(index, near.length - 1)];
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
