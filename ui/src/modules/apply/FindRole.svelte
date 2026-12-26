<script lang="ts">
  import type { BodyHost } from '../../lib/modules/types';
  import Field from '../Field.svelte';

  let { host }: { host: BodyHost } = $props();
</script>

<Field {host} id="c-role" draft="apply:new:role:role" label="Role and preferences" placeholder="Product engineer, remote" enterkeyhint="done" first />
