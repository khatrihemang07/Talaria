<!-- The PDFs to send, each with the jobs it is for. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import Switch from '../../lib/design/Switch.svelte';
  import { SETTING } from '../../shell/setting-names';
  import { useApp } from '../../shell/store.svelte';
  import { acts } from './adapter';
  import type { Changer } from './change.svelte';
  import type { ApplyResume } from './types';

  let { resumes, change }: { resumes: ApplyResume[]; change: Changer } = $props();
  const app = useApp();

  let chooser = $state<HTMLInputElement>();
  /** A chosen file waiting for its words. */
  let added = $state<{ name: string; about: string; data: string } | null>(null);
  let editing = $state<ApplyResume | null>(null);
  let unreadable = $state('');

  const base64 = (file: File) =>
    new Promise<string>((resolve, reject) => {
      const reader = new FileReader();
      reader.onload = () => resolve(String(reader.result).split(',')[1] ?? '');
      reader.onerror = () => reject(reader.error);
      reader.readAsDataURL(file);
    });
  async function chosen(input: HTMLInputElement) {
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    unreadable = '';
    try {
      added = { name: file.name.replace(/\.pdf$/i, ''), about: '', data: await base64(file) };
    } catch {
      unreadable = 'That file could not be read.';
    }
  }

  async function add(event: SubmitEvent) {
    event.preventDefault();
    if (added && (await change.run(acts.resumeAdd(added.name, added.about, added.data)))) {
      added = null;
    }
  }
  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (editing && (await change.run(acts.resumeSave(editing)))) editing = null;
  }
  function remove(event: MouseEvent & { currentTarget: HTMLElement }, r: ApplyResume) {
    event.currentTarget.focus();
    app.confirm('Remove this resume?', `${r.name} is deleted from Talaria.`, 'Remove', () => {
      editing = null;
      void change.run(acts.resumeRemove(r.id));
    });
  }
</script>

<div class="group" data-set={SETTING.applyResumes}>
  <h3>Resumes</h3>
  <p class="sub">The one that best matches a job is sent; the usual one when none stands out.</p>
  {#each resumes as r (r.id)}
    {#if editing?.id === r.id}
      <form class="editor" onsubmit={save}>
        <label><span class="label">Name</span><input class="field" autocomplete="off" required bind:value={editing.name} /></label>
        <label><span class="label">Which jobs it is for</span><input class="field" autocomplete="off" bind:value={editing.about} /></label>
        <div class="set">
          <span class="l"><b>Usual resume</b></span>
          <Switch label="Usual resume" checked={editing.usual} onchange={(on) => (editing!.usual = on)} />
        </div>
        <div class="actions">
          <button type="submit" class="btn primary" disabled={change.off || !editing.name.trim()}>Save</button>
          <button type="button" class="btn" onclick={() => (editing = null)}>Cancel</button>
          <button type="button" class="btn danger" disabled={change.off} onclick={(e) => remove(e, r)}>Remove</button>
        </div>
      </form>
    {:else}
      <button type="button" class="set fact" onclick={() => (editing = { ...r })}>
        <span class="l">
          <b>{r.name}</b>
          <small>{[r.usual ? 'Usual' : '', r.about].filter(Boolean).join(', ')}</small>
        </span>
        <span class="chev"><Icon name="chevron" /></span>
      </button>
    {/if}
  {:else}
    <p class="sub">None yet. Add a PDF before the first job.</p>
  {/each}

  {#if added}
    <form class="editor" onsubmit={add}>
      <label><span class="label">Name</span><input class="field" autocomplete="off" required bind:value={added.name} /></label>
      <label><span class="label">Which jobs it is for</span><input class="field" autocomplete="off" bind:value={added.about} /></label>
      <div class="actions">
        <button type="submit" class="btn primary" disabled={change.off || !added.name.trim()}>Add resume</button>
        <button type="button" class="btn" onclick={() => (added = null)}>Cancel</button>
      </div>
    </form>
  {:else}
    <div class="actions spaced">
      <button type="button" class="btn" disabled={change.off} onclick={() => chooser?.click()}>Choose a PDF</button>
    </div>
  {/if}
  <input class="sr" type="file" accept="application/pdf,.pdf" tabindex="-1" aria-label="Resume file" bind:this={chooser} onchange={(e) => chosen(e.currentTarget)} />
  {#if unreadable}<p class="err" role="alert">{unreadable}</p>{/if}
</div>
