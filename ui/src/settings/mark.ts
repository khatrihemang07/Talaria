import type { Attachment } from 'svelte/attachments';
import type { App } from '../shell/store.svelte';

const MARKED_FOR = 2200;

/** Arriving from search or from a module: show where the setting of this name is. */
export const found =
  (app: App, name: string): Attachment<HTMLElement> =>
  (element) => {
    if (app.settingsMark !== name) return;
    element.classList.add('marked');
    element.scrollIntoView?.({ block: 'center' });
    element
      .querySelector<HTMLElement>('button, input, select, textarea')
      ?.focus({ preventScroll: true });
    const timer = setTimeout(() => {
      app.settingsMark = null;
    }, MARKED_FOR);
    return () => {
      clearTimeout(timer);
      element.classList.remove('marked');
    };
  };
