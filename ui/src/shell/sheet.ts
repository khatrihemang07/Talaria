/** Lets a finger pull a sheet down to close it, and turn its pages sideways. */
import { scrollerOf } from './caret';
import { type Claim, claim, closes, PAST, type Point, speed, turns } from './drag';
import { haptic } from './host';

export type Pager = {
  /** Whether there is a page that way: 1 for the next, -1 for the one before. */
  has(by: 1 | -1): boolean;
  start(): void;
  move(distance: number): void;
  end(turn: -1 | 0 | 1): void;
};

type Options = { enabled: () => boolean; close: () => void; pager?: Pager | undefined };

const held = new WeakMap<HTMLElement, { offset: number; speed: number }>();
/** How far down a sheet has been pulled, and how fast it was let go. */
export const heldAt = (sheet: HTMLElement) => held.get(sheet) ?? { offset: 0, speed: 0 };

export function sheet(node: HTMLElement, options: Options) {
  let start: {
    x: number;
    y: number;
    atTop: boolean;
    typing: boolean;
    panning: boolean;
  } | null = null;
  let doing: Claim | null = null;
  let distance = 0;
  let trail: Point[] = [];
  let past = false;

  const scrim = () => node.previousElementSibling as HTMLElement | null;
  const put = (offset: number, settle = false) => {
    held.set(node, { offset, speed: 0 });
    node.style.transition = settle ? 'transform 0.24s var(--ease)' : 'none';
    node.style.transform = offset ? `translateY(${offset}px)` : '';
    const behind = scrim();
    if (!behind) return;
    behind.style.transition = settle ? 'opacity 0.24s' : 'none';
    behind.style.opacity = offset ? String(Math.max(0, 1 - offset / node.offsetHeight)) : '';
  };

  const down = (e: TouchEvent) => {
    const touch = e.touches[0];
    if (!touch || e.touches.length > 1 || !options.enabled()) {
      // A second finger ends whatever the first was doing.
      if (doing) finish(0, 0);
      start = null;
      return;
    }
    const target = e.target as Element;
    const scroller = scrollerOf(target);
    start = {
      x: touch.clientX,
      y: touch.clientY,
      atTop: !scroller || !node.contains(scroller) || scroller.scrollTop <= 0,
      typing: target === document.activeElement && target.matches('input, textarea'),
      // What scrolls sideways takes a sideways finger before the pages do.
      panning: !!target.closest('[data-pan]'),
    };
    doing = null;
    distance = 0;
    trail = [];
    past = false;
  };

  const move = (e: TouchEvent) => {
    const touch = e.touches[0];
    if (!start || !touch || doing === 'leave') return;
    if (!doing) {
      doing = claim({
        dx: touch.clientX - start.x,
        dy: touch.clientY - start.y,
        atTop: start.atTop,
        typing: start.typing,
        paged: !!options.pager && !start.panning,
      });
      if (!doing || doing === 'leave') return;
      // From here, so that nothing jumps by what it took to tell.
      start.x = touch.clientX;
      start.y = touch.clientY;
      if (doing === 'page') options.pager?.start();
    }
    if (e.cancelable) e.preventDefault();
    distance = doing === 'close' ? Math.max(0, touch.clientY - start.y) : touch.clientX - start.x;
    trail = [...trail.slice(-12), { time: e.timeStamp, at: distance }];
    if (doing === 'close') {
      put(distance);
      const now = distance > node.offsetHeight * PAST;
      if (now && !past) haptic('tick');
      past = now;
    } else {
      // Pulls hard where there is no page.
      options.pager?.move(options.pager.has(distance < 0 ? 1 : -1) ? distance : distance * 0.25);
    }
  };

  function finish(to: number, thrown: number) {
    const was = doing;
    start = null;
    doing = null;
    if (was === 'close') {
      if (closes({ distance: to, speed: thrown, height: node.offsetHeight })) {
        held.set(node, { offset: to, speed: thrown });
        options.close();
      } else put(0, true);
    } else if (was === 'page') {
      const turn = turns({ distance: to, speed: thrown, width: node.offsetWidth });
      options.pager?.end(turn && options.pager.has(turn) ? turn : 0);
    }
  }
  const up = (e: TouchEvent) => finish(distance, speed(trail, e.timeStamp));
  const cancel = () => finish(0, 0);

  node.addEventListener('touchstart', down, { passive: true });
  node.addEventListener('touchmove', move, { passive: false });
  node.addEventListener('touchend', up);
  node.addEventListener('touchcancel', cancel);
  return {
    update(next: Options) {
      options = next;
    },
    destroy() {
      node.removeEventListener('touchstart', down);
      node.removeEventListener('touchmove', move);
      node.removeEventListener('touchend', up);
      node.removeEventListener('touchcancel', cancel);
    },
  };
}
