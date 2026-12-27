<!-- Settings: the kinds of role a general resume is made for. -->
<script lang="ts">
  import { tick } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import { SETTING } from '../../shell/setting-names';
  import { useApp } from '../../shell/store.svelte';
  import { acts } from './adapter';
  import { changer } from './change.svelte';
  import type { ResumeKind } from './types';

  let { kinds }: { kinds: ResumeKind[] } = $props();
  const app = useApp();
  const change = changer(app);

  let editing = $state<{ id: string | null; name: string; about: string } | null>(null);
  let root = $state<HTMLElement>();
  const first = (form: HTMLFormElement) => form.querySelector('input')?.focus();
  async function close() {
    const id = editing?.id;
    editing = null;
    await tick();
    root?.querySelector<HTMLElement>(id ? `[data-kind="${id}"]` : '[data-add-kind]')?.focus();
  }
  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (editing && (await change.run(acts.kindSave({ ...editing })))) await close();
  }
  function remove(event: MouseEvent & { currentTarget: HTMLElement }, id: string, name: string) {
    event.currentTarget.focus();
    const at = kinds.findIndex((k) => k.id === id);
    app.confirm('Remove this kind of role?', `${name} and its general resume are removed. Your highlights stay.`, 'Remove', async () => {
      editing = null;
      if (!(await change.run(acts.kindRemove(id)))) return;
      await tick();
      const rows = root?.querySelectorAll<HTMLElement>('[data-kind]');
      (rows?.[at] ?? rows?.[at - 1] ?? root?.querySelector<HTMLElement>('[data-heading]'))?.focus();
    });
  }
</script>

{#snippet form()}
  <form class="editor" onsubmit={save} {@attach first}>
    <label><span class="label">Kind of role</span><input class="field" autocomplete="off" required placeholder="Software Engineer" bind:value={editing!.name} /></label>
    <label><span class="label">What such jobs want (optional)</span><input class="field" autocomplete="off" bind:value={editing!.about} /></label>
    <div class="actions">
      <button type="submit" class="btn primary" disabled={change.off || !editing!.name.trim()}>Save</button>
      <button type="button" class="btn" onclick={close}>Cancel</button>
      {#if editing!.id}
        <button type="button" class="btn danger" disabled={change.off} onclick={(e) => remove(e, editing!.id!, editing!.name)}>Remove</button>
      {/if}
    </div>
  </form>
{/snippet}

<div class="group" data-set={SETTING.resumeKinds} bind:this={root}>
  <h3 class="sr" tabindex="-1" data-heading>Kinds of role</h3>
  <p class="sub">Each has a general resume of its own.</p>
  {#each kinds as kind (kind.id)}
    {#if editing?.id === kind.id}
      {@render form()}
    {:else}
      <button type="button" class="set fact" data-kind={kind.id} onclick={() => (editing = { id: kind.id, name: kind.name, about: kind.about })}>
        <span class="l"><b>{kind.name}</b>{#if kind.about}<small>{kind.about}</small>{/if}</span>
        <span class="chev"><Icon name="chevron" /></span>
      </button>
    {/if}
  {:else}
    <p class="sub">None yet.</p>
  {/each}
  {#if editing && editing.id === null}
    {@render form()}
  {:else}
    <div class="actions spaced">
      <button type="button" class="btn" data-add-kind disabled={change.off} onclick={() => (editing = { id: null, name: '', about: '' })}>Add a kind of role</button>
    </div>
  {/if}
  {#if change.refused}<p class="err" role="alert">{change.refused}</p>{/if}
</div>
