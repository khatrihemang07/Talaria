/**
 * What was new or changed stays marked while it is looked at, and is marked seen on the way out.
 */
import { onDestroy } from 'svelte';
import type { BodyHost } from '../../lib/modules/types';
import { acts } from './adapter';

export function markSeenOnLeaving(host: BodyHost, root: () => Element | undefined) {
  const saw = new Set<string>();
  const module = host.module();
  onDestroy(() => {
    // A page only glimpsed while swiping past it has not been looked at.
    if (!saw.size || host.off || root()?.closest('.near')) return;
    const seen = acts.seen([...saw]);
    void module.act(seen.name, seen.input).catch(() => {});
  });
  return (ids: string[]) => {
    for (const id of ids) saw.add(id);
  };
}
