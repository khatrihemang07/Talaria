<!-- Said under a category AI guessed: kept with one press, or changed. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import type { MoneyData } from './adapter';
  import { lookOf } from './looks';

  let {
    id,
    who,
    category,
    host,
    change,
  }: {
    /** The payee, as everything paid to them is what is placed. */
    id: string;
    who: string;
    category: string;
    host: ScreenHost;
    change: (anchor: HTMLElement) => void;
  } = $props();

  const name = $derived(lookOf(host.data<MoneyData>().overview?.categories ?? [], category).name);
</script>

<div class="tx-guess" role="group" aria-label="AI's guess">
  <span><Icon name="sparkle" />AI's guess</span>
  <button type="button" class="btn" aria-label="Keep {name} for {who}" disabled={host.off} onclick={() => host.act('place', { id, category })}>Keep</button>
  <button type="button" class="btn" aria-haspopup="dialog" aria-label="Change the category of {who}" disabled={host.off} onclick={(e) => change(e.currentTarget)}>Change</button>
</div>
