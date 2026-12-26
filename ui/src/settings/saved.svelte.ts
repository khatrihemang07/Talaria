import { getContext, setContext } from 'svelte';
import type { CoreSettings } from '../lib/client/bindings';
import { useApp } from '../shell/store.svelte';

const SHOWN_FOR = 1600;

/** The quiet "Saved" beside the setting that just changed. */
export class Saved {
  name = $state('');
  #timer: ReturnType<typeof setTimeout> | undefined;

  flash(name: string) {
    this.name = name;
    clearTimeout(this.#timer);
    this.#timer = setTimeout(() => {
      this.name = '';
    }, SHOWN_FOR);
  }
}

const KEY = Symbol('saved');
export const provideSaved = () => setContext(KEY, new Saved());
export const useSaved = () => getContext<Saved>(KEY);

/** Save a setting and say so beside the row of that name. */
export function useSettingSaver() {
  const app = useApp();
  const saved = useSaved();
  return async (name: string, patch: Partial<CoreSettings>) => {
    if (await app.set(patch)) saved.flash(name);
  };
}
