<!-- What stands where an item has not been read. -->
<script lang="ts">
  import type { ItemRead } from '../../lib/modules/types';

  let { read }: { read: ItemRead<unknown> } = $props();
  const said = $derived(
    read.state === 'missing'
      ? 'That is no longer there.'
      : read.state === 'offline'
        ? 'That is not in the saved copy.'
        : (read.reason ?? 'Reading'),
  );
</script>

<p class="quiet" role="status">{said}</p>
