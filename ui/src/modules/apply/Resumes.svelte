<!-- The PDFs to send, each with the jobs it is for. -->
<script lang="ts">
  import { tick } from 'svelte';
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
  let root = $state<HTMLElement>();

  /** A form that opens takes the focus; one that closes gives it back to what opened it. */
  const first = (form: HTMLFormElement) => form.querySelector('input')?.focus();
  async function back(selector: string) {
    await tick();
    root?.querySelector<HTMLElement>(selector)?.focus();
  }
  function cancel() {
    const id = editing?.id;
    added = editing = null;
    void back(id ? `[data-resume="${id}"]` : '[data-choose]');
  }

  /** The most a paired device's one request carries, with the file written out as text. */
  const FROM_AFAR = 750_000;
  const size = (bytes: number) =>
    bytes < 1_000_000 ? `${Math.round(bytes / 1000)} KB` : `${(bytes / 1_000_000).toFixed(1)} MB`;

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
    if (app.device.role !== 'engine' && file.size > FROM_AFAR) {
      unreadable = `That file is ${size(file.size)}. From this device a resume can be ${size(FROM_AFAR)} at most: add it on the Mac.`;
      return;
    }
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
      void back('[data-choose]');
    }
  }
  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (editing && (await change.run(acts.resumeSave(editing)))) cancel();
  }
  function remove(event: MouseEvent & { currentTarget: HTMLElement }, r: ApplyResume) {
    event.currentTarget.focus();
    app.confirm('Remove this resume?', `${r.name} is deleted from Talaria. Its file is kept only if an application was sent with it.`, 'Remove', () => {
      editing = null;
      void change.run(acts.resumeRemove(r.id));
    });
  }
</script>

<div class="group" data-set={SETTING.applyResumes} bind:this={root}>
  <!-- The subpage's header already shows the title. -->
  <h3 class="sr">Resumes</h3>
  <p class="sub">The one that best matches a job is sent; the usual one when none stands out.</p>
  {#each resumes as r (r.id)}
    {#if editing?.id === r.id}
      <form class="editor" onsubmit={save} {@attach first}>
        <label><span class="label">Name</span><input class="field" autocomplete="off" required bind:value={editing.name} /></label>
        <label><span class="label">Which jobs it is for</span><input class="field" autocomplete="off" bind:value={editing.about} /></label>
        <div class="set">
          <span class="l"><b>Usual resume</b></span>
          <Switch label="Usual resume" checked={editing.usual} onchange={(on) => (editing!.usual = on)} />
        </div>
        <div class="actions">
          <button type="submit" class="btn primary" disabled={change.off || !editing.name.trim()}>Save</button>
          <button type="button" class="btn" onclick={cancel}>Cancel</button>
          <button type="button" class="btn danger" disabled={change.off} onclick={(e) => remove(e, r)}>Remove</button>
        </div>
      </form>
    {:else}
      <button type="button" class="set fact" data-resume={r.id} onclick={() => (editing = { ...r })}>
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
    <form class="editor" onsubmit={add} {@attach first}>
      <label><span class="label">Name</span><input class="field" autocomplete="off" required bind:value={added.name} /></label>
      <label><span class="label">Which jobs it is for</span><input class="field" autocomplete="off" bind:value={added.about} /></label>
      <div class="actions">
        <button type="submit" class="btn primary" disabled={change.off || !added.name.trim()}>Add resume</button>
        <button type="button" class="btn" onclick={cancel}>Cancel</button>
      </div>
    </form>
  {:else}
    <div class="actions spaced">
      <button type="button" class="btn" data-choose disabled={change.off} onclick={() => chooser?.click()}>Choose a PDF</button>
    </div>
  {/if}
  <input class="sr" type="file" accept="application/pdf,.pdf" tabindex="-1" aria-label="Resume file" bind:this={chooser} onchange={(e) => chosen(e.currentTarget)} />
  {#if unreadable || change.refused}<p class="err" role="alert">{unreadable || change.refused}</p>{/if}
</div>
