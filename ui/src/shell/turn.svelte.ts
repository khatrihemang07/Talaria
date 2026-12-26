/** The pages either side of the open item, shown only while a finger turns to them. */
import { flushSync } from 'svelte';
import { haptic } from './host';
import type { ModalController } from './modal-controller.svelte';
import type { Pager } from './sheet';

const SETTLE = 220;

export class PageTurner implements Pager {
  beside = $state.raw<{ by: 1 | -1; key: string }[]>([]);
  /** What holds the page and its neighbours, and moves with the finger. */
  track = $state<HTMLElement>();
  #timer: ReturnType<typeof setTimeout> | undefined;

  constructor(private modal: ModalController) {}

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
    this.#put(-turn * (this.track?.offsetWidth ?? 0), true);
    if (turn) haptic('tick');
    this.#land = () => {
      clearTimeout(this.#timer);
      this.#land = null;
      // In one step, so the page never shows twice or not at all.
      flushSync(() => {
        if (turn) this.modal.step(turn);
        this.beside = [];
      });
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
