/** Asks again every couple of seconds while something moves on by itself. */
import type { App } from '../../shell/store.svelte';

export function whileBusy(app: App, busy: () => boolean) {
  const going = $derived(busy() && !app.offline);
  $effect(() => {
    if (!going) return;
    const timer = setInterval(() => void app.refresh(undefined, ['money']), 2000);
    return () => clearInterval(timer);
  });
}
