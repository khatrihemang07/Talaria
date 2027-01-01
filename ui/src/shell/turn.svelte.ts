/** The pages either side of the open item, shown only while a finger turns to them. */
import { flushSync } from 'svelte';
import { haptic } from './host';
import type { Pager } from './sheet';

const SETTLE = 220;

/** What is turned through: the item dialog's queue, or a module window's own group. */
export type Turned = {
  readonly queue: { readonly keys: readonly string[]; readonly at: number } | null | undefined;
  turning: boolean;
  step(by: number): unknown;
};

export class PageTurner implements Pager {
  beside = $state.raw<{ by: 1 | -1; key: string }[]>([]);
  /** What holds the page and its neighbours, and moves with the finger. */
  track = $state<HTMLElement>();
  #timer: ReturnType<typeof setTimeout> | undefined;

  constructor(private modal: Turned) {}

  #key(by: 1 | -1): string | undefined {
    const queue = this.modal.queue;
    return queue?.keys[queue.at + by];
  }
  has(by: 1 | -1) {
    return this.#key(by) !== undefined;
  }

  start() {
    // Caught while still settling: finish that turn first.
    this.#land?.();
    this.modal.turning = true;
    if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
    this.beside = ([-1, 1] as const).flatMap((by) => {
      const key = this.#key(by);
      return key === undefined ? [] : [{ by, key }];
    });
  }
  move(distance: number) {
    this.#put(distance, false);
  }

  #land: (() => void) | null = null;

  end(turn: -1 | 0 | 1) {
    // By name: the list may change before the page lands.
    const to = this.beside.find((page) => page.by === turn)?.key;
    this.#put(-turn * (this.track?.offsetWidth ?? 0), true);
    if (turn) haptic('tick');
    this.#land = () => {
      clearTimeout(this.#timer);
      this.#land = null;
      // In one step, so the page never shows twice or not at all.
      flushSync(() => {
        const { queue, turning } = this.modal;
        this.modal.turning = false;
        this.beside = [];
        // Closed on the way, or the item has gone.
        const at = to === undefined ? -1 : (queue?.keys.indexOf(to) ?? -1);
        if (queue && turning && at >= 0) this.modal.step(at - queue.at);
      });
      if (this.modal.queue && document.activeElement === document.body)
        document.getElementById('modal')?.focus({ preventScroll: true });
      this.#put(0, false);
    };
    this.#timer = setTimeout(() => this.#land?.(), SETTLE);
  }

  #put(x: number, settle: boolean) {
    if (!this.track) return;
    this.track.style.transition = settle ? `transform ${SETTLE}ms var(--ease)` : 'none';
    this.track.style.transform = x ? `translateX(${x}px)` : '';
  }
}
