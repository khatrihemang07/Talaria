<script lang="ts">
  import { tick } from 'svelte';
  import Icon from '../lib/design/Icon.svelte';
  import { type Layer, useApp } from './store.svelte';
  import { type Command, rootCommands, type Step } from './commands';
  import Dialog from './Dialog.svelte';
  import { filterCommands } from './search';

  let { layer }: { layer: Extract<Layer, { kind: 'find' }> } = $props();
  const app = useApp();

  // svelte-ignore state_referenced_locally
  let query = $state(layer.seed);
  let step = $state.raw<Step | null>(null);
  let selected = $state(0);
  let input = $state<HTMLInputElement>();
  let box = $state<HTMLElement>();

  const button = () =>
    app.mode === 'phone'
      ? null
      : (document.getElementById('searchbtn')?.getBoundingClientRect() ?? null);
  let from = $state.raw(button());
  $effect(() => {
    void app.width;
    from = button();
  });
  const place = $derived(
    from &&
      `left:auto;transform:none;top:${from.top}px;right:${window.innerWidth - from.right}px;max-height:calc(100vh - ${from.top + 16}px - var(--safe-bottom) - var(--keyboard))`,
  );

  const shown = $derived(
    filterCommands(step ? step.items() : rootCommands(app, layer.target), query, !!step),
  );

  async function point(next: number) {
    selected = next;
    await tick();
    box?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: 'nearest' });
  }
  function setStep(next: Step | null) {
    step = next;
    selected = 0;
    query = '';
    input?.focus();
  }
  function pick(command: Command) {
    if (command.step) return setStep(command.step());
    app.close(layer);
    command.run?.();
  }
  function keydown(event: KeyboardEvent) {
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault();
      const by = event.key === 'ArrowDown' ? 1 : shown.length - 1;
      if (shown.length) void point((selected + by) % shown.length);
    } else if (event.key === 'Enter') {
      const command = shown[selected];
      if (command) {
        event.preventDefault();
        pick(command);
      }
    } else if (event.key === 'Backspace' && !query && step) {
      event.preventDefault();
      setStep(null);
    }
  }
</script>

<Dialog {layer} kind="find" label="Command menu" initial="input" {from} style={place ?? undefined}>
  <div class="cin">
    {#if step}
      <button type="button" class="crumb" aria-label="Back one step" onclick={() => setStep(null)}>{step.title}</button>
    {/if}
    <input
      bind:this={input}
      value={query}
      placeholder={step?.prompt ?? 'Search or run a command'}
      aria-label="Search or run a command"
      role="combobox"
      aria-expanded="true"
      aria-controls="qf-list"
      aria-activedescendant={shown.length ? `qf-${selected}` : undefined}
      autocomplete="off"
      oninput={(e) => {
        query = e.currentTarget.value;
        selected = 0;
        if (box) box.scrollTop = 0;
      }}
      onkeydown={keydown}
    />
  </div>
  <div class="results" role="listbox" id="qf-list" aria-label="Results" bind:this={box}>
    {#each shown as command, i (i)}
      {#if command.sec !== shown[i - 1]?.sec}<div class="csec" role="presentation">{command.sec}</div>{/if}
      <button type="button" class="res" role="option" id="qf-{i}" tabindex="-1" aria-selected={i === selected} onclick={() => pick(command)}>
        <Icon name={command.icon} />
        <span class="txt">
          <span>{#each [...command.label] as letter, at (at)}{#if command.hit.includes(at)}<mark>{letter}</mark>{:else}{letter}{/if}{/each}</span>
          {#if command.hint}<span class="sub">{command.hint}</span>{/if}
        </span>
        {#if command.step}<Icon name="chevron" />{:else if command.key && app.keyHints}<span class="kbd">{command.key}</span>{/if}
      </button>
    {:else}
      <p class="quiet">Nothing matches. Try fewer letters.</p>
    {/each}
  </div>
  {#if app.keyHints}
    <div class="cfoot"><span>↑ ↓ to move</span><span>Return to run</span><span>Esc to close</span></div>
  {/if}
</Dialog>
