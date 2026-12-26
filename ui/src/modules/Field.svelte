<!-- A labelled field of a form in the modal. Its text is a draft, so closing keeps it. -->
<script lang="ts">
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
  }: {
    host: BodyHost;
    draft: string;
    id: string;
    label: string;
    type?: string;
    rows?: number;
    placeholder?: string;
    inputmode?: 'decimal';
    first?: boolean;
  } = $props();

  const value = $derived(host.draft(draft) ?? '');
  const invalid = $derived(host.problem?.field === id || undefined);
  function typed(e: Event & { currentTarget: HTMLInputElement | HTMLTextAreaElement }) {
    host.setDraft(draft, e.currentTarget.value);
    host.clearProblem();
  }
</script>

<div>
  <label class="label" for={id}>{label}</label>
  {#if rows}
    <textarea class="field" {id} {rows} {value} use:grow={value} data-first={first || undefined} aria-invalid={invalid} oninput={typed}></textarea>
  {:else}
    <input class="field" {id} {type} {placeholder} {inputmode} {value} data-first={first || undefined} aria-invalid={invalid} oninput={typed} />
  {/if}
</div>
