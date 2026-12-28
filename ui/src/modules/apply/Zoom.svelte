<!--
  A page's picture, fitted to the sheet's width. Two fingers or a double tap zoom in, and a finger
  moves around it.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import type { PanelHost } from '../../lib/modules/types';
  import { pinch } from './pinch';

  let {
    src,
    title,
    host,
    start = 1,
    made = false,
    back,
  }: {
    src: string;
    title: string;
    host: PanelHost;
    /** How far in it opens: words that are to be read start larger than a phone is wide. */
    start?: number;
    /** It is a resume, on white paper. */
    made?: boolean;
    /** Where it is shown inside another dialog: back to that. */
    back?: () => void;
  } = $props();

  let close = $state<HTMLButtonElement>();
  onMount(() => {
    if (back) close?.focus();
  });
</script>

<header class="mh">
  <b>{title}</b><span class="pos"></span>
  <button type="button" class="ibtn" aria-label={back ? 'Back' : 'Close'} data-first bind:this={close} onclick={() => (back ? back() : host.close())}><Icon name={back ? 'back' : 'close'} /></button>
</header>
<!-- A finger moving sideways here moves the picture, and so do the keyboard's arrows. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div class="mbody zoom" data-pan use:pinch={start} tabindex="0" role="group" aria-label={title}>
  <img {src} alt={title} class:made />
</div>
