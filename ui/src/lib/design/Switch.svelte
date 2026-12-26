<script lang="ts">
  let {
    label,
    checked,
    onchange,
    disabled = false,
  }: { label: string; checked: boolean; onchange: (value: boolean) => void; disabled?: boolean } =
    $props();
</script>

<button
  type="button"
  class="switch"
  role="switch"
  aria-checked={checked}
  aria-label={label}
  {disabled}
  onclick={() => onchange(!checked)}
></button>
