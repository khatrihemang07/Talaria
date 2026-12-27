<!-- Mail's places on a phone, in from the left. -->
<script lang="ts">
  import type { PanelHost } from '../../lib/modules/types';
  import Places from './Places.svelte';
  import type { Screen } from './view.svelte';

  let { screen, host }: { screen: Screen; host: PanelHost } = $props();
</script>

<div class="fmail f-drawer">
  <Places {screen} chosen={() => host.close()} />
</div>
