<script lang="ts">
  import Icon from '../lib/design/Icon.svelte';
  import PlaceIcon from './PlaceIcon.svelte';
  import { useApp } from './store.svelte';

  let {
    place,
    onclick,
    ontip,
    onuntip,
    count = 0,
    current = false,
    id = undefined,
  }: {
    place: string;
    onclick: () => void;
    ontip: (text: string, el: HTMLElement) => void;
    onuntip: () => void;
    count?: number;
    current?: boolean;
    id?: string;
  } = $props();

  const app = useApp();
  const label = $derived(place === 'settings' ? 'Settings' : app.nameOf(place));
</script>

<button
  type="button"
  class="nav"
  {id}
  aria-label={count ? `${label}, ${count} waiting` : label}
  aria-current={current ? 'page' : undefined}
  {onclick}
  onmouseenter={(e) => ontip(label, e.currentTarget)}
  onmouseleave={onuntip}
  onfocus={(e) => ontip(label, e.currentTarget)}
  onblur={onuntip}
>
  {#if place === 'settings'}<Icon name="gear" />{:else}<PlaceIcon {place} />{/if}
  <span class="lbl">{label}</span>
  {#if count}<span class="n" aria-hidden="true">{count}</span>{/if}
</button>
