import { getContext, setContext } from 'svelte';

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
