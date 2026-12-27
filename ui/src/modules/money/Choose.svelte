<!-- One of a few: the system's list with a mouse, a sheet of them on a phone. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import Choices from './Choices.svelte';

  let {
    id,
    label,
    value,
    options,
    host,
    onchange,
  }: {
    id: string;
    label: string;
    value: string;
    options: { value: string; label: string }[];
    host: ScreenHost;
    onchange: (value: string) => void;
  } = $props();
  const current = $derived(options.find((o) => o.value === value)?.label ?? '');

  const show = (anchor: HTMLElement) =>
    host.panel(
      {
        kind: 'menu',
        label,
        component: Choices,
        props: { title: label, options, value, choose: onchange },
      },
      anchor,
    );
</script>

<label for={id}>{label}</label>
{#if host.phone}
  <button type="button" {id} class="field tx-choose" aria-label="{label}: {current}" aria-haspopup="dialog" onclick={(e) => show(e.currentTarget)}>
    <span class="grow">{current}</span><Icon name="down" />
  </button>
{:else}
  <select {id} class="field" {value} onchange={(e) => onchange(e.currentTarget.value)}>
    {#each options as o (o.value)}<option value={o.value}>{o.label}</option>{/each}
  </select>
{/if}
