<!-- Who wrote, in one line: names are whole or not there. -->
<script lang="ts">
  import type { ScreenHost } from '../../lib/modules/types';
  import Face from './Face.svelte';

  let { senders, host, most = 4, people = false }: { senders: { who: string; domain: string }[]; host: ScreenHost; most?: number; people?: boolean } =
    $props();
</script>

<span class="f-senders">
  {#each senders.slice(0, most) as sender (sender.who)}
    <span class="f-sender"><Face who={sender.who} domain={sender.domain} person={people} size={16} {host} /><span>{sender.who}</span></span>
  {/each}
  {#if senders.length > most}<span class="f-more">+{senders.length - most}</span>{/if}
</span>
