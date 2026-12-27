/**
 * Shrinks a figure that is wider than its room, so that it never loses a digit. Measured, not
 * reckoned: Android draws text larger than CSS knows of.
 *
 * Put it on a `span` of the figure alone, inside a block whose width its words do not decide.
 */
export function shrinkToFit(node: HTMLElement) {
  node.dataset.fit = '';
  const box = node.parentElement ?? node;
  const run = () => {
    node.style.fontSize = '';
    const style = getComputedStyle(box);
    const padding = (side: string) => Number.parseFloat(side) || 0;
    const room = box.clientWidth - padding(style.paddingLeft) - padding(style.paddingRight);
    const wide = node.offsetWidth;
    // A percentage is of the size around it, which is already drawn as large as it will be.
    if (room > 0 && wide > room) node.style.fontSize = `${Math.floor((room / wide) * 100)}%`;
  };
  run();
  const sizes = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(run);
  sizes?.observe(box);
  const words = new MutationObserver(run);
  words.observe(node, { childList: true, characterData: true, subtree: true });
  return () => {
    sizes?.disconnect();
    words.disconnect();
  };
}
