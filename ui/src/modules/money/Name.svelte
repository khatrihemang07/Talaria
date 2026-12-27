<!-- A payee's name, which the user may change. An empty one brings back the statements' own. -->
<script lang="ts">
  import { tick } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import type { MoneyFace } from './types';
  import Unsaved from './Unsaved.svelte';

  let { face, was, host }: { face: MoneyFace; was: string | null; host: ScreenHost } = $props();

  let renaming = $state<string | null>(null);
  let field = $state<HTMLInputElement>();
  let pencil = $state<HTMLButtonElement>();
  const editing = $derived(renaming !== null && renaming === face.id);

  async function start() {
    renaming = face.id;
    await tick();
    field?.focus();
    field?.select();
  }
  const key = $derived(`money:name:${face.id}`);
  const wasKey = $derived(`money:name-was:${face.id}`);
  const typed = $derived(host.draft(key));
  let saving = $state(false);
  const unsaved = $derived(!editing && !saving && typed !== undefined && typed !== face.name);
  const changed = $derived(host.draft(wasKey) !== face.name);

  function forget(name: string, was: string) {
    host.setDraft(name, undefined);
    host.setDraft(was, undefined);
  }
  /** Sends what is kept, and keeps it on until the Mac has taken it. */
  async function send(id: string, name: string, was: string) {
    const text = host.draft(name);
    if (text === undefined) return;
    saving = true;
    if ((await host.act('rename_payee', { id, name: text })) && host.draft(name) === text)
      forget(name, was);
    saving = false;
  }
  async function save() {
    if (!editing) return;
    const name = field!.value.trim();
    renaming = null;
    if (name === face.name) return forget(key, wasKey);
    host.setDraft(key, name);
    host.setDraft(wasKey, face.name);
    await send(face.id!, key, wasKey);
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
    <input class="field" aria-label="Payee name" maxlength="60" value={typed ?? face.name} bind:this={field} onkeydown={keys} onblur={save} />
  {:else}
    <h3>{face.name}</h3>
    {#if face.id}
      <button type="button" class="ibtn" aria-label="Rename payee" disabled={host.off} bind:this={pencil} onclick={start}><Icon name="pencil" /></button>
    {/if}
  {/if}
</div>
{#if unsaved}
  <Unsaved what="name" said={typed ? `Not saved: “${typed}”` : 'Not saved: the name in the statements'} newer={changed ? face.name : null} off={host.off} save={() => send(face.id!, key, wasKey)} discard={() => forget(key, wasKey)} />
{/if}
{#if was}<p class="sub">Printed as {was}</p>{/if}
