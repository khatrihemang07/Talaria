<!-- Files that could not be added, each with its reason and Dismiss. -->
<script lang="ts">
  import { tick } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import { useApp } from '../../shell/store.svelte';
  import type { MoneyData } from './adapter';
  import { uploadsOf } from './uploads.svelte';

  let { host }: { host: ScreenHost } = $props();
  const app = useApp();
  const failed = $derived(host.data<MoneyData>().overview?.reading.failed ?? []);
  const uploads = $derived(uploadsOf(app));

  let list = $state<HTMLElement>();
  // The button pressed goes with its file: the next one takes the keyboard.
  async function dismiss(button: HTMLButtonElement, leaveOut: () => unknown) {
    const at = [...(list?.querySelectorAll('button') ?? [])].indexOf(button);
    await leaveOut();
    await tick();
    const buttons = list?.querySelectorAll('button');
    buttons?.[Math.min(at, buttons.length - 1)]?.focus();
  }
  const drop = (key: number) => {
    uploads.refused = uploads.refused.filter((x) => x.key !== key);
  };
</script>

<ul bind:this={list} class="tx-failed surface" aria-label="Files that could not be added">
  {#each uploads.refused as f (f.key)}
    <li>
      <span class="ic" aria-hidden="true"><Icon name="warn" /></span>
      <span class="grow"><b>{f.file}</b><small>{f.reason}</small></span>
      <button type="button" class="btn" aria-label="Dismiss {f.file}" onclick={(e) => dismiss(e.currentTarget, () => drop(f.key))}>Dismiss</button>
    </li>
  {/each}
  {#each failed as f (f.id)}
    <li>
      <span class="ic" aria-hidden="true"><Icon name="warn" /></span>
      <span class="grow"><b>{f.file}</b><small>{f.reason}</small></span>
      <button type="button" class="btn" aria-label="Dismiss {f.file}" disabled={host.off} onclick={(e) => dismiss(e.currentTarget, () => host.act('leave_out', { id: f.id }))}>Dismiss</button>
    </li>
  {/each}
</ul>
