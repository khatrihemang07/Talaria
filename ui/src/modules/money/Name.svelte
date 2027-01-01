<!-- A payee's name, which the user may change. An empty one brings back the statements' own. -->
<script lang="ts">
  import type { ScreenHost } from '../../lib/modules/types';
  import Rename from './Rename.svelte';
  import type { MoneyFace } from './types';

  let { face, was, host }: { face: MoneyFace; was: string | null; host: ScreenHost } = $props();
</script>

<Rename id={face.id} name={face.name} action="rename_payee" field="Payee name" button="Rename payee" empty="the name in the statements" max={60} {host} />
{#if was}<p class="sub">Printed as {was}</p>{/if}
