/** Decisions about fitting a narrow screen with large system text, where CSS alone cannot tell. */

const GAP = 8;

/** Whether the header's title (with anything beside it) and its buttons need two lines. */
export function stacksHead(w: { available: number; title: number; inline: number; tools: number }) {
  return w.title + (w.inline ? w.inline + GAP : 0) + GAP + w.tools > w.available;
}

/** Narrower than this, in unzoomed pixels, a waiting row's button goes under its words. */
const ROOM_BESIDE = 340;
export const actionsBelow = (width: number, zoom: number) => width / zoom < ROOM_BESIDE;

/** The most the labels of the tab bar and sidebar grow with system text. */
const MOST = 1.15;
export const chromeScale = (zoom: number) => Math.min(zoom, MOST) / zoom;

/**
 * The system's text zoom, which scales font sizes but not lengths: one unwrapped line of 100px type
 * measures it.
 */
export function textZoom(doc: Document = document): number {
  const probe = doc.createElement('div');
  probe.textContent = 'M';
  probe.style.cssText =
    'position:absolute;visibility:hidden;font-size:100px;line-height:1;white-space:nowrap';
  doc.body.append(probe);
  const height = probe.offsetHeight;
  probe.remove();
  return height > 0 ? height / 100 : 1;
}
