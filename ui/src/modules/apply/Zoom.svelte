<!-- A page's picture larger than the phone is wide, to be moved around with a finger. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import type { PanelHost } from '../../lib/modules/types';

  let { data, title, host }: { data: string; title: string; host: PanelHost } = $props();
</script>

<header class="mh">
  <b>{title}</b><span class="pos"></span>
  <button type="button" class="ibtn" aria-label="Close" data-first onclick={() => host.close()}><Icon name="close" /></button>
</header>
<!-- A finger moving sideways here moves the picture. -->
<div class="mbody zoom" data-pan>
  <img src="data:image/webp;base64,{data}" alt={title} />
</div>
