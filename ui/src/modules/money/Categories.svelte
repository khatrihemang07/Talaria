<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';

  let {
    categories,
    current,
    suggest = null,
    numbered = false,
    disabled = false,
    onpick,
  }: {
    categories: string[];
    current: string | null;
    suggest?: string | null;
    numbered?: boolean;
    disabled?: boolean;
    onpick: (category: string) => void;
  } = $props();
</script>

<div class="chips" role="group" aria-label="Category">
  {#each categories as c, i (c)}
    <button type="button" class="chip" {disabled} aria-pressed={current === c} onclick={() => onpick(c)}>
      {#if numbered}<span class="kbd" aria-hidden="true">{i + 1}</span>{/if}
      {#if current === c}<Icon name="check" />{/if}
      {c}{!current && c === suggest ? ' (suggested)' : ''}
    </button>
  {/each}
</div>
