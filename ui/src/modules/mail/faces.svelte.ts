/** Senders' icons, asked once a domain and kept while the app is open. */
import { SvelteMap } from 'svelte/reactivity';
import type { ScreenHost } from '../../lib/modules/types';
import { queries } from './adapter';

const found = new SvelteMap<string, string>();
const asked = new Set<string>();

export const faceOf = (domain: string) => found.get(domain);

export function askFace(host: ScreenHost, domain: string) {
  if (!domain || asked.has(domain)) return;
  asked.add(domain);
  void queries
    .icon(host.query, domain)
    .then((answer) => {
      // Only a picture carried with the answer: nothing is asked of anywhere else.
      if (answer?.picture?.startsWith('data:image/')) found.set(domain, answer.picture);
    })
    .catch(() => asked.delete(domain));
}
