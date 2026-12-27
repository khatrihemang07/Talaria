<!-- A quiet word that Mail found senders, until one is decided or the word is dismissed. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import { plural } from './format';

  let { count, host }: { count: number; host: ScreenHost } = $props();

  /** How many there were when it was last dismissed: more of them say it again. */
  const KEY = 'talaria.money.senders-dismissed';
  const read = () => {
    try {
      return Number(localStorage.getItem(KEY) ?? 0);
    } catch {
      return 0;
    }
  };
  let dismissed = $state(read());
  function dismiss() {
    dismissed = count;
    try {
      localStorage.setItem(KEY, String(count));
    } catch {
      // Said again after a restart.
    }
  }
</script>

{#if count > dismissed}
  <div class="tx-strip tx-senders surface">
    <span class="grow">Mail has statements from {plural(count, 'sender')}.</span>
    <button type="button" class="btn" onclick={() => host.openSettings('mail')}>Choose senders</button>
    <button type="button" class="ibtn" aria-label="Dismiss: statements from Mail" onclick={dismiss}><Icon name="close" /></button>
  </div>
{/if}
