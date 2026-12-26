<script lang="ts">
  import type { Tint } from '../modules/types';
  import Icon from './Icon.svelte';
  import type { IconName } from './icons';

  let { icon, tint }: { icon: IconName; tint: Tint } = $props();
</script>

<span class="tile {tint}" aria-hidden="true"><Icon name={icon} /></span>
