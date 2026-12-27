<!-- What one column can be narrowed by: its own values with their counts, days, or words. -->
<script lang="ts">
  import { untrack } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import { type ApplyData, queries } from './adapter';
  import type { ApplyChoice, ApplyColumn, ApplyColumnFilter } from './types';
  import { addDays, columnOf, filterOf, listInput, viewOf, withFilter } from './view';
  import { choiceWords } from './words';

  let { host, column }: { host: ScreenHost; column: ApplyColumn } = $props();

  const c = $derived(columnOf(column));
  const view = $derived(viewOf(host.view()));
  const filter = $derived(filterOf(view.filters, column));
  const set = (patch: Partial<ApplyColumnFilter>) =>
    host.setView({ filters: withFilter(view.filters, column, patch) });

  /** More than this are searched. */
  const MANY = 8;
  let choices = $state.raw<ApplyChoice[] | null>(null);
  let failed = $state(false);
  let narrow = $state('');
  let asked = 0;
  // Counted again when what else is filtered changes.
  const input = $derived(JSON.stringify({ ...listInput(view), before: undefined }));
  $effect(() => {
    void [input, host.data<ApplyData>().readAt];
    if (c.filter !== 'choices') return;
    const turn = ++asked;
    untrack(() => {
      queries
        .choices((name, value) => host.query(name, value), { column, list: listInput(view) })
        .then((got) => {
          if (turn !== asked) return;
          choices = got.choices;
          failed = false;
        })
        .catch(() => {
          if (turn === asked) failed = true;
        });
    });
  });

  const words = (value: string) => choiceWords(column, value);
  /** An offer reads as what asks, so the two are one choice. */
  const keys = (value: string) => (column === 'state' && value === 'asks' ? ['asks', 'offer'] : [value]);
  const listed = $derived.by(() => {
    const out: ApplyChoice[] = [];
    for (const x of choices ?? []) {
      const value = column === 'state' && x.value === 'offer' ? 'asks' : x.value;
      const at = out.findIndex((o) => o.value === value);
      if (at < 0) out.push({ value, count: x.count });
      else out[at] = { value, count: out[at]!.count + x.count };
    }
    return out;
  });
  const ticked = (value: string) => keys(value).some((k) => filter.values.includes(k));
  const shown = $derived(
    // What is ticked stays in sight, or it could not be taken off.
    listed.filter((x) => ticked(x.value) || words(x.value).toLowerCase().includes(narrow.toLowerCase())),
  );
  const toggle = (value: string) =>
    set({ values: ticked(value) ? filter.values.filter((v) => !keys(value).includes(v)) : [...filter.values, ...keys(value)] });

  const today = $derived(host.now.date);
  const presets = $derived([
    { label: 'Any time', from: null, to: null },
    { label: 'Today', from: today, to: today },
    { label: 'Last 7 days', from: addDays(today, -6), to: today },
    { label: 'Last 30 days', from: addDays(today, -29), to: today },
  ]);

  let timer: ReturnType<typeof setTimeout> | undefined;
  function contains(text: string) {
    clearTimeout(timer);
    timer = setTimeout(() => set({ text: text.trim() || null }), 250);
  }
</script>

{#if c.filter === 'text'}
  <label class="fsel"><span class="label">Contains</span><input class="field" value={filter.text ?? ''} oninput={(e) => contains(e.currentTarget.value)} /></label>
{:else if c.filter === 'date'}
  <div class="opts">
    {#each presets as p (p.label)}
      {@const chosen = filter.from === p.from && filter.to === p.to}
      <button type="button" class="opt" aria-pressed={chosen} onclick={() => set({ from: p.from, to: p.to })}><span>{p.label}</span>{#if chosen}<Icon name="check" />{/if}</button>
    {/each}
    <label class="fsel"><span class="label">From</span><input class="field" type="date" value={filter.from ?? ''} onchange={(e) => set({ from: e.currentTarget.value || null })} /></label>
    <label class="fsel"><span class="label">To</span><input class="field" type="date" value={filter.to ?? ''} onchange={(e) => set({ to: e.currentTarget.value || null })} /></label>
  </div>
{:else if choices}
  <div class="opts">
    {#if listed.length > MANY}
      <input class="field" type="search" aria-label="Find in {c.label}" placeholder="Find" value={narrow} oninput={(e) => (narrow = e.currentTarget.value)} />
    {/if}
    <div class="clist" role="group" aria-label={c.label}>
      {#each shown as x (x.value)}
        <label class="check2"><input type="checkbox" checked={ticked(x.value)} onchange={() => toggle(x.value)} /><span class="grow">{words(x.value)}</span><span class="n">{x.count}</span></label>
      {/each}
    </div>
  </div>
{:else}
  <p class="sub" role="status">{failed ? 'That could not be read.' : 'Reading'}</p>
{/if}
