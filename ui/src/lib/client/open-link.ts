import { invoke, isTauri } from '@tauri-apps/api/core';

/** What may be handed to the system: a page, or a new mail. */
const OPENS = /^(https?|mailto):/i;

/** Open a link outside Talaria, in the browser or the mail program the device uses. */
export function openLink(url: string): void {
  if (!OPENS.test(url)) return;
  if (isTauri()) void invoke('open_link', { url }).catch(() => {});
  else window.open(url, '_blank', 'noopener,noreferrer');
}
