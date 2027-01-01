<script lang="ts">
  import { arrowStep } from './radio';

  let {
    label,
    options,
    value,
    onchange,
    extra = '',
    disabled = false,
  }: {
    label: string;
    options: { value: string; label: string }[];
    value: string;
    onchange: (value: string) => void;
    extra?: string;
    disabled?: boolean;
  } = $props();
</script>

<div class="seg {extra}" role="radiogroup" aria-label={label}>
  {#each options as option, i (option.value)}
    <button
      type="button"
      role="radio"
      aria-checked={option.value === value}
      tabindex={option.value === value || (i === 0 && !options.some((o) => o.value === value)) ? 0 : -1}
      {disabled}
      onclick={() => onchange(option.value)}
      onkeydown={(e) => arrowStep(e, i, options.length, (n) => onchange(options[n]!.value))}
    >
      {option.label}
    </button>
  {/each}
</div>
