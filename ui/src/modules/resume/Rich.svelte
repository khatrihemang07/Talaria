<!-- A line of a page, where **words** are bold. -->
<script lang="ts">
  let { text }: { text: string } = $props();
  const parts = $derived(text.split('**'));
</script>

{#each parts as part, i (i)}{#if i % 2 && i < parts.length - 1}<strong>{part}</strong>{:else}{part}{/if}{/each}
