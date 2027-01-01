<!--
  From and To, each typed or chosen from columns of years, months and days. A year is enough.
  What is given applies at once; what cannot be taken stays in its field, and is said.
-->
<script lang="ts">
  import { untrack } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import DateColumns from './DateColumns.svelte';
  import {
    dayOf,
    type End,
    type Given,
    givenOf,
    NOT_A_DATE,
    readEnd,
    said,
    settle,
    spanSaid,
  } from './dates';

  let {
    from,
    to,
    max = undefined,
    onchange,
    host,
    check = () => '',
    days = true,
  }: {
    /** `2026-05-01`, or empty where that end is not set. */
    from: string;
    to: string;
    /** The last day that may be chosen. */
    max?: string;
    onchange: (from: string, to: string) => void;
    host: ScreenHost;
    /** What else is wrong with two days, or nothing. */
    check?: (from: string, to: string) => string;
    /** Say the days under the fields, where nothing near them does. */
    days?: boolean;
  } = $props();

  const ENDS: { end: End; name: string }[] = [
    { end: 'from', name: 'From' },
    { end: 'to', name: 'To' },
  ];
  const id = $props.id();

  /** How each end was last given, which may be coarser or finer than its day alone tells. */
  let chosen: Record<End, Given | null> = { from: null, to: null };
  const prop = (end: End) => (end === 'from' ? from : to);
  function given(end: End): Given | null {
    const day = prop(end);
    const kept = chosen[end];
    if (!day) return null;
    return kept && dayOf(kept, end) === day ? kept : givenOf(day, end);
  }
  const shown = (end: End) => {
    const g = given(end);
    return g ? said(g) : '';
  };

  let text = $state({ from: '', to: '' });
  let wrong = $state('');
  /** The field the message is about. */
  let marked = $state<End>();
  // Days changed here or elsewhere are written out again; the same days are no change.
  const asked = $derived(`${from} ${to}`);
  $effect.pre(() => {
    void asked;
    untrack(() => {
      text = { from: shown('from'), to: shown('to') };
      clear();
    });
  });
  function clear() {
    wrong = '';
    marked = undefined;
  }
  function refuse(end: End, why: string) {
    wrong = why;
    marked = end;
    return { from, to, wrong };
  }

  /** One end given: the days it makes, or why not. */
  function apply(end: End, one: Given | null) {
    const ends = { from: given('from'), to: given('to'), [end]: one };
    const pair = settle(ends.from, ends.to, end);
    if (max && one && dayOf(one, 'from') > max) return refuse(end, `Choose a day up to ${spanSaid('', max).slice(6)}.`);
    const day = (e: End) => {
      const d = pair[e] ? dayOf(pair[e], e) : '';
      return max && d > max ? max : d;
    };
    const next = { from: day('from'), to: day('to') };
    const why = check(next.from, next.to);
    if (why) return refuse(end, why);
    chosen = pair;
    text = { from: pair.from ? said(pair.from) : '', to: pair.to ? said(pair.to) : '' };
    clear();
    if (next.from !== from || next.to !== to) onchange(next.from, next.to);
    return { ...next, wrong: '' };
  }

  function commit(end: End) {
    const typed = text[end].trim();
    if (typed === shown(end)) return clear();
    const one = readEnd(typed, host.now.date);
    if (typed && !one) refuse(end, NOT_A_DATE);
    else apply(end, one);
  }

  function open(end: End, name: string, anchor: HTMLElement) {
    const props = { end, given: given(end), from, to, max, pick: (one: Given) => apply(end, one) };
    host.panel({ kind: 'menu', label: name, component: DateColumns, props, width: 590 }, anchor);
  }

  function keys(e: KeyboardEvent, end: End, name: string) {
    const field = e.currentTarget as HTMLInputElement;
    if (e.key === 'Enter') {
      e.preventDefault();
      commit(end);
    } else if (e.key === 'ArrowDown') {
      e.preventDefault();
      open(end, name, field.parentElement!);
    } else if (e.key === 'Escape' && text[end] !== shown(end)) {
      // The first Escape puts the field back, and stays.
      e.preventDefault();
      e.stopPropagation();
      text[end] = shown(end);
      clear();
    }
  }
</script>

<div class="tx-dates" role="group" aria-label="Dates">
  {#each ENDS as { end, name } (end)}
    <div class="end">
      <label for="{id}-{end}">{name}</label>
      <span class="box">
        <input
          id="{id}-{end}"
          class="field"
          type="text"
          autocomplete="off"
          spellcheck="false"
          aria-invalid={marked === end || undefined}
          bind:value={text[end]}
          oninput={clear}
          onchange={() => commit(end)}
          onkeydown={(e) => keys(e, end, name)}
        />
        <button type="button" class="ibtn" aria-haspopup="dialog" aria-label="Choose {name}" onclick={(e) => open(end, name, e.currentTarget.parentElement!)}>
          <Icon name="down" />
        </button>
      </span>
    </div>
  {/each}
  {#if days && spanSaid(from, to)}<p class="said">{spanSaid(from, to)}</p>{/if}
  <p class="err" role="alert">{wrong}</p>
</div>
