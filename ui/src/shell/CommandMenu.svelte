<script lang="ts">
  import { onMount, tick } from 'svelte';
  import Icon from '../lib/design/Icon.svelte';
  import { type Layer, useApp } from './store.svelte';
  import { type Command, phoneOrder, rootCommands, type Step } from './commands';
  import Dialog from './Dialog.svelte';
  import PlaceIcon from './PlaceIcon.svelte';
  import { filterCommands } from './search';

  let { layer }: { layer: Extract<Layer, { kind: 'find' }> } = $props();
  const app = useApp();

  // svelte-ignore state_referenced_locally
  let query = $state(layer.seed);
  let step = $state.raw<Step | null>(null);
  let selected = $state(0);
  let input = $state<HTMLInputElement>();
  let box = $state<HTMLElement>();

  const phone = $derived(app.mode === 'phone');

  /** Search opens out of its button for a mouse; touch screens have their own ways. */
  const button = () =>
    phone || window.matchMedia?.('(pointer: coarse)').matches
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

  const commands = $derived.by(() => {
    if (step) return step.items();
    const all = rootCommands(app, layer.target);
    return phone && !query.trim() ? phoneOrder(app, all) : all;
  });
  const shown = $derived(filterCommands(commands, query, !!step));

  function type(value: string) {
    query = value;
    selected = 0;
    if (box) box.scrollTop = 0;
  }
  /** A finger scrolling the results puts the keyboard away; a tap that wobbles does not. */
  const SLOP = 8;
  let pressed = 0;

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
  /** The system's Back undoes a choice before it closes search. */
  const stepBack = () => {
    if (!step) return false;
    setStep(null);
    return true;
  };
  onMount(() => {
    layer.stepBack = stepBack;
  });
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

<Dialog {layer} kind="find" label="Command menu" initial="input" clear={phone} {from} style={place ?? undefined}>
  <div class="cin">
    {#if phone}
      <button type="button" class="ibtn" aria-label={step ? 'Back one step' : 'Close search'} onclick={() => (step ? setStep(null) : app.close(layer))}>
        <Icon name="back" />
      </button>
    {:else if step}
      <button type="button" class="crumb" aria-label="Back one step" onclick={() => setStep(null)}>{step.title}</button>
    {/if}
    <input
      bind:this={input}
      value={query}
      placeholder={step?.prompt ?? (phone ? 'Search Talaria' : 'Search or run a command')}
      aria-label={phone ? 'Search Talaria' : 'Search or run a command'}
      inputmode={phone ? 'search' : undefined}
      enterkeyhint={phone ? 'search' : undefined}
      autocapitalize={phone ? 'off' : undefined}
      role="combobox"
      aria-expanded="true"
      aria-controls="qf-list"
      aria-activedescendant={shown.length ? `qf-${selected}` : undefined}
      autocomplete="off"
      oninput={(e) => type(e.currentTarget.value)}
      onkeydown={keydown}
    />
    {#if phone && query}
      <button type="button" class="ibtn" aria-label="Clear search" onclick={() => { type(''); input?.focus(); }}>
        <Icon name="close" />
      </button>
    {/if}
  </div>
  <!-- The field holds focus and drives the list; a finger only scrolls it. -->
  <!-- svelte-ignore a11y_interactive_supports_focus -->
  <div
    class="results"
    role="listbox"
    id="qf-list"
    aria-label="Results"
    bind:this={box}
    ontouchstart={(e) => (pressed = e.touches[0]?.clientY ?? 0)}
    ontouchmove={(e) => {
      if (phone && Math.abs((e.touches[0]?.clientY ?? pressed) - pressed) > SLOP) input?.blur();
    }}
  >
    {#each shown as command, i (i)}
      {#if command.sec !== shown[i - 1]?.sec}<div class="csec" role="presentation">{command.sec}</div>{/if}
      <button type="button" class="res" role="option" id="qf-{i}" tabindex="-1" aria-selected={i === selected} onclick={() => pick(command)}>
        {#if phone && command.module}<PlaceIcon place={command.module} />{:else}<Icon name={command.icon} />{/if}
        <span class="txt">
          <span>{#each [...command.label] as letter, at (at)}{#if command.hit.includes(at)}<mark>{letter}</mark>{:else}{letter}{/if}{/each}</span>
          {#if command.hint}<span class="sub">{command.hint}</span>{/if}
        </span>
        {#if command.step}<Icon name="chevron" />{:else if command.key && app.keyHints}<span class="kbd">{command.key}</span>{/if}
      </button>
    {:else}
      {#if !app.reading}<p class="quiet">Nothing matches. Try fewer letters.</p>{/if}
    {/each}
    {#if app.reading && !step}<p class="quiet" role="status">Still reading.</p>{/if}
  </div>
  {#if app.keyHints}
    <div class="cfoot"><span>↑ ↓ to move</span><span>Return to run</span><span>Esc to close</span></div>
  {/if}
</Dialog>
