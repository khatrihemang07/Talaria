<!-- Which days are looked at: kinds of period, From and To for one's own, and a label between
     arrows. Each part shows where it is given. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import Segmented from '../../lib/design/Segmented.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import DatePick from './DatePick.svelte';
  import { LONGEST } from './view';

  let {
    kinds = undefined,
    kind = '',
    onkind = () => {},
    label = undefined,
    onearlier = null,
    onlater = null,
    ontoday = null,
    from = '',
    to = '',
    max = undefined,
    ondates = undefined,
    host = undefined,
    compact = false,
    onchoose = () => {},
  }: {
    kinds?: { value: string; label: string }[];
    kind?: string;
    onkind?: (kind: string) => void;
    label?: string;
    /** None where there is nothing that way. */
    onearlier?: (() => void) | null;
    onlater?: (() => void) | null;
    /** Given where the days shown have moved away from today. */
    ontoday?: (() => void) | null;
    from?: string;
    to?: string;
    max?: string;
    /** Asks for From and To, which need `host` too. */
    ondates?: (from: string, to: string) => void;
    host?: ScreenHost;
    /** A phone: the kind is one button, and `onchoose` offers the others from it. */
    compact?: boolean;
    onchoose?: (anchor: HTMLElement) => void;
  } = $props();
  // No kind marked: the days shown are none of theirs, and the label says which they are.
  const chosen = $derived(kinds?.find((k) => k.value === kind)?.label ?? 'Period');

  /** The engine takes both days, ten years apart at most. */
  function check(first: string, last: string) {
    if (!first || !last) return 'Choose a From and a To date.';
    return (Date.parse(last) - Date.parse(first)) / 86_400_000 > LONGEST ? 'Choose ten years or less.' : '';
  }
</script>

<div class="tx-period">
  {#if kinds && compact}
    <button type="button" class="tx-chip kind" aria-haspopup="dialog" aria-label="Period: {chosen}. Change" onclick={(e) => onchoose(e.currentTarget)}>
      <span>{chosen}</span><Icon name="down" />
    </button>
  {:else if kinds}
    <Segmented label="Period" options={kinds} value={kind} onchange={onkind} />
  {/if}
  {#if ondates && host}
    <DatePick {from} {to} {max} {host} {check} days={label === undefined} onchange={ondates} />
  {/if}
  {#if label !== undefined}
    <div class="step">
      <button type="button" class="ibtn boxed" aria-label="Period before" title="Period before" aria-disabled={!onearlier} onclick={() => onearlier?.()}><Icon name="back" /></button>
      <b aria-live="polite">{label}</b>
      <button type="button" class="ibtn boxed" aria-label="Period after" title="Period after" aria-disabled={!onlater} onclick={() => onlater?.()}><Icon name="chevron" /></button>
    </div>
  {/if}
  {#if ontoday}<button type="button" class="btn" onclick={() => ontoday?.()}>Today</button>{/if}
</div>
