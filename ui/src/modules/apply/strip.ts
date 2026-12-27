/**
 * The days of a week where seven do not fit: a whole number of them across, so that none is cut at
 * rest, with the day asked for, or else today, in sight.
 */

/** How many cells of `widest` fit across, and how wide each is then. */
export function across(room: number, widest: number, gap: number, days = 7) {
  const count = Math.max(1, Math.floor((room + gap) / (widest + gap)));
  return count >= days ? null : { count, width: (room - gap * (count - 1)) / count };
}

/** The first cell shown, so that `wanted` is the last in sight, or as near the start as it is. */
export const firstShown = (wanted: number, count: number, days = 7) =>
  Math.max(0, Math.min(wanted - count + 1, days - count));

export function strip(node: HTMLElement, _week?: unknown) {
  function lay() {
    const cells = [...node.children] as HTMLElement[];
    node.style.removeProperty('--cell');
    const gap = Number.parseFloat(getComputedStyle(node).columnGap) || 0;
    const widest = Math.max(0, ...cells.map((c) => c.scrollWidth));
    const got =
      node.clientWidth && widest ? across(node.clientWidth, widest, gap, cells.length) : null;
    if (!got) return;
    node.style.setProperty('--cell', `${got.width}px`);
    const wanted = cells.findIndex((c) => c.matches('[aria-pressed="true"], .today'));
    // Another week, with neither, starts at its beginning.
    node.scrollLeft = firstShown(Math.max(0, wanted), got.count, cells.length) * (got.width + gap);
  }
  lay();
  // The room changes as the device turns, and the words as their size does.
  const room = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(() => lay());
  room?.observe(node);
  for (const word of node.querySelectorAll('span')) room?.observe(word);
  return {
    update() {
      lay();
    },
    destroy() {
      room?.disconnect();
    },
  };
}
