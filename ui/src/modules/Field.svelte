<!-- A labelled field of a form in the modal. Its text is a draft, so closing keeps it. -->
<script lang="ts">
  import { onMount } from 'svelte';
  import type { BodyHost } from '../lib/modules/types';
  import { grow } from '../shell/grow';

  let {
    host,
    draft,
    id,
    label,
    type = 'text',
    rows = 0,
    placeholder = undefined,
    inputmode = undefined,
    first = false,
    autocapitalize = undefined,
    enterkeyhint = 'next',
  }: {
    host: BodyHost;
    draft: string;
    id: string;
    label: string;
    type?: string;
    rows?: number;
    placeholder?: string;
    inputmode?: 'decimal' | 'email';
    first?: boolean;
    autocapitalize?: 'off' | 'words';
    /** `enter` moves on to a larger field, which Android's own Next does not reach. */
    enterkeyhint?: 'next' | 'done' | 'enter';
  } = $props();

  let area = $state<HTMLTextAreaElement>();
  // A draft taken up again is taken up at its end.
  onMount(() => area?.setSelectionRange(area.value.length, area.value.length));
  const value = $derived(host.draft(draft) ?? '');
  const invalid = $derived(host.problem?.field === id || undefined);
  function typed(e: Event & { currentTarget: HTMLInputElement | HTMLTextAreaElement }) {
    host.setDraft(draft, e.currentTarget.value);
    host.clearProblem();
  }
  function moveOn(e: KeyboardEvent & { currentTarget: HTMLElement }) {
    if (e.key !== 'Enter' || enterkeyhint !== 'enter' || host.keyHints || e.isComposing) return;
    e.preventDefault();
    const fields = [...(e.currentTarget.closest('.mc')?.querySelectorAll<HTMLElement>('.field') ?? [])];
    fields[fields.indexOf(e.currentTarget) + 1]?.focus();
  }
</script>

<div>
  <label class="label" for={id}>{label}</label>
  {#if rows}
    <textarea class="field" bind:this={area} {id} {rows} {value} {autocapitalize} use:grow={value} data-first={first || undefined} aria-invalid={invalid} oninput={typed}></textarea>
  {:else}
    <input class="field" {id} {type} {placeholder} {inputmode} {value} {autocapitalize} {enterkeyhint} autocomplete="off" data-first={first || undefined} aria-invalid={invalid} oninput={typed} onkeydown={moveOn} />
  {/if}
  {#if invalid}<div class="err" role="alert" data-problem>{host.problem?.message}</div>{/if}
</div>
