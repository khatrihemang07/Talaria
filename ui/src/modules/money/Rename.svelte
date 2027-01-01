<!--
  A name the user may change where it stands. What is typed is kept until the Mac has taken it,
  so that a name it refuses is not lost.
-->
<script lang="ts">
  import { tick } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import Unsaved from './Unsaved.svelte';

  let {
    id,
    name,
    action,
    field: fieldName,
    button,
    empty,
    emptyKeeps = false,
    max,
    heading = 'h3',
    hint = '',
    host,
  }: {
    /** None where the name cannot be changed. */
    id: string | null;
    name: string;
    action: 'rename_payee' | 'rename_account' | 'rename_group';
    /** What the field and the pencil are called. */
    field: string;
    button: string;
    /** What an empty name stands for, said where it never reached the Mac. */
    empty: string;
    /** An empty name asks for nothing. */
    emptyKeeps?: boolean;
    max: number;
    heading?: 'h2' | 'h3';
    /** Said under the field, which then has a Save button too. */
    hint?: string;
    host: ScreenHost;
  } = $props();

  let renaming = $state<string | null>(null);
  let input = $state<HTMLInputElement>();
  let pencil = $state<HTMLButtonElement>();
  const editing = $derived(renaming !== null && renaming === id);

  async function start() {
    renaming = id;
    await tick();
    input?.focus();
    input?.select();
    // Above a phone's keyboard.
    input?.scrollIntoView?.({ block: 'nearest' });
  }
  const key = $derived(`money:name:${id}`);
  const wasKey = $derived(`money:name-was:${id}`);
  const typed = $derived(host.draft(key));
  let saving = $state(false);
  const unsaved = $derived(!editing && !saving && typed !== undefined && typed !== name);
  const changed = $derived(host.draft(wasKey) !== name);

  function forget(draft: string, was: string) {
    host.setDraft(draft, undefined);
    host.setDraft(was, undefined);
  }
  /** Sends what is kept, and keeps it on until the Mac has taken it. */
  async function send(of: string, draft: string, was: string) {
    const text = host.draft(draft);
    if (text === undefined) return;
    saving = true;
    if ((await host.act(action, { id: of, name: text })) && host.draft(draft) === text)
      forget(draft, was);
    saving = false;
  }
  async function save() {
    if (!editing) return;
    const text = input!.value.trim();
    renaming = null;
    if (text === name || (!text && emptyKeeps)) return forget(key, wasKey);
    host.setDraft(key, text);
    host.setDraft(wasKey, name);
    await send(id!, key, wasKey);
  }
  async function keys(e: KeyboardEvent) {
    if (e.key !== 'Enter' && e.key !== 'Escape') return;
    // Return and Escape are the field's here, not the dialog's.
    e.preventDefault();
    e.stopPropagation();
    if (e.key === 'Enter') await save();
    else renaming = null;
    await tick();
    pencil?.focus();
  }
</script>

<div class="tx-name">
  {#if editing}
    <input class="field" aria-label={fieldName} maxlength={max} value={typed ?? name} bind:this={input} onkeydown={keys} onblur={save} />
    {#if hint}
      <!-- A press would leave the field first, which saves too. -->
      <button type="button" class="btn primary" onpointerdown={(e) => e.preventDefault()} onclick={save}>Save</button>
    {/if}
  {:else}
    <svelte:element this={heading} class="tx-named">{name}</svelte:element>
    {#if id}
      <button type="button" class="ibtn" aria-label={button} disabled={host.off} bind:this={pencil} onclick={start}><Icon name="pencil" /></button>
    {/if}
  {/if}
</div>
{#if editing && hint}<p class="sub">{hint}</p>{/if}
{#if unsaved}
  <Unsaved what="name" said={typed ? `Not saved: “${typed}”` : `Not saved: ${empty}`} newer={changed ? name : null} off={host.off} save={() => send(id!, key, wasKey)} discard={() => forget(key, wasKey)} />
{/if}
