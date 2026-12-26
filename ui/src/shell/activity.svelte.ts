/** The Activity page: its filters and the entries read so far. */
import type { ActivityEntry, Api } from '../lib/client/bindings';
import { type App, messageOf } from './store.svelte';

type Params = Api['activity_page']['params'];

export class ActivityController {
  filter = $state({ module: '', device: '', words: '' });
  entries = $state.raw<ActivityEntry[]>([]);
  /** Pass as `before` for the older ones; null at the end. */
  next = $state<number | null>(null);
  modules = $state.raw<string[]>([]);
  devices = $state.raw<string[]>([]);
  loaded = $state(false);
  failed = $state('');
  /** The next reading starts over instead of reaching back to what is shown. */
  #fresh = true;
  #turn = 0;
  #busy = false;

  constructor(private app: App) {}

  get filtered(): boolean {
    const { module, device, words } = this.filter;
    return !!(module || device || words.trim());
  }

  reset() {
    this.filter = { module: '', device: '', words: '' };
    this.entries = [];
    this.next = null;
    this.loaded = false;
    this.#fresh = true;
  }

  set(patch: Partial<ActivityController['filter']>) {
    this.filter = { ...this.filter, ...patch };
    this.#fresh = true;
    void this.load();
  }

  #params(before?: number): Params {
    const { module, device, words } = this.filter;
    return {
      ...(before === undefined ? {} : { before }),
      ...(module ? { module } : {}),
      ...(device ? { device } : {}),
      ...(words.trim() ? { words: words.trim() } : {}),
    };
  }

  /** Read from the newest back to the oldest shown, so entries update where they are. */
  async load() {
    const turn = ++this.#turn;
    const oldest = this.#fresh ? undefined : this.entries.at(-1)?.id;
    try {
      let page = await this.app.client.call('activity_page', this.#params());
      const entries = [...page.entries];
      while (oldest !== undefined && page.next !== null && page.next > oldest) {
        page = await this.app.client.call('activity_page', this.#params(page.next));
        entries.push(...page.entries);
      }
      if (turn !== this.#turn) return;
      this.entries = entries;
      this.next = page.next;
      this.modules = page.modules;
      this.devices = page.devices;
      this.loaded = true;
      this.failed = '';
      this.#fresh = false;
    } catch (error) {
      if (turn !== this.#turn) return;
      this.app.noteFailure(error);
      this.failed = messageOf(error);
    }
  }

  async more() {
    if (this.next === null || this.#busy || this.app.offline) return;
    this.#busy = true;
    const turn = this.#turn;
    try {
      const page = await this.app.client.call('activity_page', this.#params(this.next));
      if (turn === this.#turn) {
        this.entries = [...this.entries, ...page.entries];
        this.next = page.next;
      }
    } catch (error) {
      this.app.noteFailure(error);
      this.app.toasts.show(messageOf(error));
    }
    this.#busy = false;
  }
}
