<!--
  A page's picture, fitted to the sheet's width. Two fingers or a double tap zoom in, and a finger
  moves around it.
-->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import type { PanelHost } from '../../lib/modules/types';
  import { pinch } from './pinch';

  let { src, title, host }: { src: string; title: string; host: PanelHost } = $props();
</script>

<header class="mh">
  <b>{title}</b><span class="pos"></span>
  <button type="button" class="ibtn" aria-label="Close" data-first onclick={() => host.close()}><Icon name="close" /></button>
</header>
<!-- A finger moving sideways here moves the picture. -->
<div class="mbody zoom" data-pan use:pinch>
  <img {src} alt={title} />
</div>
