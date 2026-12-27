/** Decisions about fitting a narrow screen with large text, where CSS alone cannot tell. */
import type { CoreSettings } from '../lib/client/bindings';

export type TextSize = CoreSettings['textSize'];

/** What each chosen size multiplies the type by; `--ts` in tokens.css repeats these. */
export const TEXT_SIZES: Record<TextSize, number> = {
  small: 0.93,
  standard: 1,
  large: 1.1,
  extra_large: 1.2,
};

/** The sizes as they are offered, smallest first. */
export const TEXT_SIZE_OPTIONS: { value: TextSize; label: string }[] = [
  { value: 'small', label: 'Small' },
  { value: 'standard', label: 'Standard' },
  { value: 'large', label: 'Large' },
  { value: 'extra_large', label: 'Extra large' },
];

/** An older Mac sends no size, and an unknown one means nothing here. */
export const textSizeOf = (value: unknown): TextSize =>
  Object.hasOwn(TEXT_SIZES, String(value)) ? (value as TextSize) : 'standard';

/**
 * Narrower than this, in pixels at Standard size, a waiting row's button goes under its words. It
 * was 340 when a phone's words were those of Large.
 */
const ROOM_BESIDE = 340 / TEXT_SIZES.large;
export const actionsBelow = (width: number, zoom: number) => width / zoom < ROOM_BESIDE;

/** The most the labels of the tab bar and sidebar grow with system text and chosen size. */
const MOST = 1.15;
/**
 * What those labels are multiplied by in the style sheets, where the system's zoom is applied again:
 * `zoom` is system x chosen size.
 */
export const chromeScale = (zoom: number, system = zoom) => Math.min(zoom, MOST) / system;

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
