const CLOSE_AFTER = 100;

/**
 * Swipe a sheet down by its handle or header. Only those start it, so scrolling the body never
 * fights it.
 */
export function swipeDown(
  node: HTMLElement,
  options: { enabled: () => boolean; close: () => void },
) {
  let startY: number | null = null;
  const sheet = () => node.closest<HTMLElement>('.dialog');
  const reset = () => {
    startY = null;
    const s = sheet();
    if (s) s.style.transform = '';
  };
  const down = (e: PointerEvent) => {
    if (!options.enabled() || (e.target as Element).closest('button')) return;
    startY = e.clientY;
    node.setPointerCapture(e.pointerId);
  };
  const move = (e: PointerEvent) => {
    const s = sheet();
    if (startY !== null && s)
      s.style.transform = `translateY(${Math.max(0, e.clientY - startY)}px)`;
  };
  const up = (e: PointerEvent) => {
    if (startY === null) return;
    const far = e.clientY - startY > CLOSE_AFTER;
    reset();
    if (far) options.close();
  };
  node.addEventListener('pointerdown', down);
  node.addEventListener('pointermove', move);
  node.addEventListener('pointerup', up);
  node.addEventListener('pointercancel', reset);
  return {
    destroy() {
      node.removeEventListener('pointerdown', down);
      node.removeEventListener('pointermove', move);
      node.removeEventListener('pointerup', up);
      node.removeEventListener('pointercancel', reset);
    },
  };
}
