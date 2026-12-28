<!-- Which days are looked at: kinds of period, a label between arrows, and From and To. Each part
     shows where it is given. -->
<script lang="ts">
  import { untrack } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import Segmented from '../../lib/design/Segmented.svelte';
  import { putBack, setDay } from './put-back';
  import { dayRefused } from './view';

  let {
    kinds = undefined,
    kind = '',
    onkind = () => {},
    label = undefined,
    onearlier = null,
    onlater = null,
    from = '',
    to = '',
    max = undefined,
    ondates = undefined,
    check = () => '',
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
    from?: string;
    to?: string;
    max?: string;
    /** Either day may be left empty, for everything before or after the other. */
    ondates?: (from: string, to: string) => void;
    /** What else is wrong with the days typed, or nothing. */
    check?: (from: string, to: string) => string;
    /** A phone: the kind is one button, and `onchoose` offers the others from it. */
    compact?: boolean;
    onchoose?: (anchor: HTMLElement) => void;
  } = $props();
  const chosen = $derived(kinds?.find((k) => k.value === kind)?.label ?? '');

  // Derived, so that the same days read again are no change to what is being typed.
  const given = $derived({ from, to, kind });
  const days = $derived(`${given.from} ${given.to}`);
  const sort = $derived(given.kind);
  // What is being typed, until it is asked for.
  let first = $state(untrack(() => from));
  let last = $state(untrack(() => to));
  $effect(() => {
    void days;
    untrack(() => {
      first = from;
      last = to;
    });
  });
  let wrong = $state('');
  /** The fields the message is about. */
  let marked = $state.raw({ from: false, to: false });
  const unmarked = () => {
    wrong = '';
    marked = { from: false, to: false };
  };
  // Days changed otherwise: what was said of the last ones no longer holds.
  $effect(() => {
    void [days, sort];
    untrack(unmarked);
  });
  let toField = $state<HTMLInputElement>();
  let fromField = $state<HTMLInputElement>();

  /** Changing a field is answering the message, which goes at once. */
  function typed(e: KeyboardEvent) {
    if (!['Tab', 'Enter', 'Shift', 'Escape'].includes(e.key)) unmarked();
  }
  const undoFrom = (field: HTMLInputElement) => {
    unmarked();
    first = from;
    setDay(field, from);
  };
  const undoTo = (field: HTMLInputElement) => {
    unmarked();
    last = to;
    setDay(field, to);
  };

  /** Why one field's day cannot be asked for. A day that is not real reads as nothing typed. */
  const fault = (field: HTMLInputElement | undefined, day: string) =>
    field?.validity.badInput ? 'That is not a whole, real date.' : day ? dayRefused(day) : '';

  function show(e: SubmitEvent) {
    e.preventDefault();
    const [one, other] = [fault(fromField, first), fault(toField, last)];
    wrong =
      one ||
      other ||
      check(first, last) ||
      (!first && !last
        ? 'Choose a From or a To date.'
        : first && last && first > last
          ? 'From is after To.'
          : '');
    if (!wrong) {
      unmarked();
      return ondates?.(first, last);
    }
    // The one that is bad, else the one left empty, else the last of the two.
    const atFrom = one || other ? !!one : !first;
    marked = { from: atFrom, to: !atFrom };
    (atFrom ? fromField : toField)?.focus();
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
  {#if label !== undefined}
    <div class="step">
      <button type="button" class="ibtn boxed" aria-label="Period before" title="Period before" aria-disabled={!onearlier} onclick={() => onearlier?.()}><Icon name="back" /></button>
      <b aria-live="polite">{label}</b>
      <button type="button" class="ibtn boxed" aria-label="Period after" title="Period after" aria-disabled={!onlater} onclick={() => onlater?.()}><Icon name="chevron" /></button>
    </div>
  {/if}
  {#if ondates}
    <form class="dates" novalidate onsubmit={show}>
      <label><span class="label">From</span><input class="field" type="date" {max} aria-invalid={marked.from || undefined} bind:value={first} bind:this={fromField} oninput={unmarked} onkeydown={typed} {@attach putBack(undoFrom)} /></label>
      <label><span class="label">To</span><input class="field" type="date" {max} aria-invalid={marked.to || undefined} bind:value={last} bind:this={toField} oninput={unmarked} onkeydown={typed} {@attach putBack(undoTo)} /></label>
      <button type="submit" class="btn primary">Show</button>
      <p class="err" role="alert">{wrong}</p>
    </form>
  {/if}
</div>
