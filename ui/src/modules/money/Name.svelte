<!-- A payee's name, which the user may change. An empty one brings back the statements' own. -->
<script lang="ts">
  import { tick } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import type { MoneyFace } from './types';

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
  async function save() {
    if (!editing) return;
    const name = field!.value.trim();
    const id = face.id!;
    renaming = null;
    if (name !== face.name) await host.act('rename_payee', { id, name });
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
    <input class="field" aria-label="Payee name" maxlength="60" value={face.name} bind:this={field} onkeydown={keys} onblur={save} />
  {:else}
    <h3>{face.name}</h3>
    {#if face.id}
      <button type="button" class="ibtn" aria-label="Rename payee" disabled={host.off} bind:this={pencil} onclick={start}><Icon name="pencil" /></button>
    {/if}
  {/if}
</div>
{#if was}<p class="sub">Printed as {was}</p>{/if}
