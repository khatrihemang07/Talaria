<script lang="ts">
  import { ICONS, type IconName } from './icons';

  let { name }: { name: IconName } = $props();
</script>

<!-- The markup is one of the constants in icons.ts, never data. -->
<svg viewBox="0 0 24 24" aria-hidden="true">{@html ICONS[name]}</svg>
