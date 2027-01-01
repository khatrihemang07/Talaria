<!-- Words with an estimated amount in them: "≈" to the eye, "about" to a screen reader. -->
<script lang="ts">
  import { spoken } from './format';

  let { said }: { said: string } = $props();
  const heard = $derived(spoken(said));
</script>

{#if heard === said}{said}{:else}<span aria-hidden="true">{said}</span><span class="sr">{heard}</span>{/if}
