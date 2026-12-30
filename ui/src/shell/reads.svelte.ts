/**
 * Items read one at a time, as they are shown: the open one and the ones either side of it. What
 * was read stays while it is read again, and an answer only ever lands on its own item.
 */
import { untrack } from 'svelte';
import { SvelteMap } from 'svelte/reactivity';
import { ApiError } from '../lib/client/client';
import type { ItemRead } from '../lib/modules/types';
import { refOf } from './modal-controller.svelte';
import type { App } from './store.svelte';

/** How soon, and how often, to ask again about something still arriving. */
const AGAIN = 700;
const TIMES = 40;
/** How often after that, for what is known to take long. */
const SLOWER = 3000;

export class ItemReads {
  #held = new SvelteMap<string, ItemRead>();
  /** The newest request for each item. */
  #asked = new Map<string, number>();
  #told = new Set<string>();
  #current: string | null = null;
  #turn = 0;
  #timer: ReturnType<typeof setTimeout> | undefined;
  #again = 0;

  constructor(private app: App) {}

  get(key: string): ItemRead | undefined {
    return this.#held.get(key);
  }

  /** The item on screen and its neighbours. Anything else is let go. */
  want(current: string, around: (string | undefined)[]) {
    untrack(() => {
      if (current !== this.#current) this.#again = 0;
      this.#current = current;
      const keys = [current, ...around].filter((k): k is string => !!k && this.#reads(k));
      for (const key of [...this.#held.keys()]) if (!keys.includes(key)) this.#drop(key);
      for (const key of keys) if (!this.#held.has(key)) void this.#read(key);
      this.#tell(current);
      this.#follow(current);
    });
  }

  /** Something changed: read what is held again, of the modules named or of all. */
  refresh(modules: string[] | null = null) {
    untrack(() => {
      for (const key of this.#held.keys())
        if (!modules || modules.includes(refOf(key).module)) void this.#read(key);
    });
  }

  /** Read an item again, and say when the answer is in place. */
  again(key: string): Promise<void> {
    return untrack(() => (this.#held.has(key) ? this.#read(key) : Promise.resolve()));
  }

  clear() {
    clearTimeout(this.#timer);
    this.#again = 0;
    this.#held.clear();
    this.#asked.clear();
    this.#told.clear();
    this.#current = null;
  }

  #reads(key: string) {
    const { module, id } = refOf(key);
    const ui = this.app.ui(module);
    const form = id.startsWith('new:') && !ui?.readsForm?.(id);
    return !form && !!ui?.open && this.app.isOn(module);
  }

  #drop(key: string) {
    this.#held.delete(key);
    this.#asked.delete(key);
  }

  async #read(key: string) {
    const { module, id } = refOf(key);
    const turn = ++this.#turn;
    this.#asked.set(key, turn);
    if (!this.#held.has(key)) this.#held.set(key, { state: 'loading' });

    let next: ItemRead;
    try {
      const got = await this.app.readItem(module, id);
      next = { state: 'ready', value: got.value, live: got.live };
    } catch (error) {
      const code = error instanceof ApiError ? error.code : null;
      const kept = this.#held.get(key);
      if (code === 'not_found') next = { state: 'missing' };
      else if (kept?.value !== undefined) next = kept;
      else if (code === 'unreachable') next = { state: 'offline' };
      else next = { state: 'failed', reason: error instanceof Error ? error.message : '' };
    }
    // Asked again since, or no longer wanted.
    if (this.#asked.get(key) !== turn) return;
    this.#held.set(key, next);
    if (this.#current !== key) return;
    this.#tell(key);
    this.#follow(key);
  }

  /** Ask again shortly while the item on screen is still arriving. */
  #follow(key: string) {
    clearTimeout(this.#timer);
    const read = this.#held.get(key);
    const ui = this.app.ui(refOf(key).module);
    const coming = !!read?.live && !this.app.offline && ui?.arriving?.(read.value);
    if (!coming) return;
    const soon = this.#again++ < TIMES;
    if (!soon && coming !== 'long') return;
    this.#timer = setTimeout(() => void this.#read(key), soon ? AGAIN : SLOWER);
  }

  /** The first time an item is on screen with what it says, the module hears of it once. */
  #tell(key: string) {
    const read = this.#held.get(key);
    if (this.#told.has(key) || !read?.live || this.app.offline) return;
    const { module, id } = refOf(key);
    if (this.app.locked(module)) return;
    this.#told.add(key);
    const act = this.app.ui(module)?.shown?.(id);
    if (!act) return;
    void this.app
      .quietly(module, act.name, act.input)
      // What it set going may already show.
      .then(() => {
        if (this.#held.has(key)) void this.#read(key);
      })
      .catch(() => {});
  }
}
