<!-- The box that takes anything about the user's work: words, a folder of code, or a file. -->
<script lang="ts">
  import { tick } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import type { BodyHost } from '../../lib/modules/types';
  import { useApp } from '../../shell/store.svelte';
  import { grow } from '../../shell/grow';

  let { keys, prompt, host }: { keys: { text: string; repo: string; file: string }; prompt: string; host: BodyHost } = $props();
  const app = useApp();

  const text = $derived(host.draft(keys.text) ?? '');
  const repo = $derived(host.draft(keys.repo));
  const file = $derived(host.draft(keys.file));
  const fileName = $derived(file ? (JSON.parse(file) as { name: string }).name : '');
  const invalid = $derived(host.problem?.field === 'resume-tell' ? host.problem.message : '');

  /** The most a paired device's one request carries, with the file written out as text. */
  const FROM_AFAR = 750_000;
  const MOST = 8_000_000;
  let unreadable = $state('');
  let chooser = $state<HTMLInputElement>();
  let folder = $state<HTMLInputElement>();

  const set = (key: string, value: string | undefined) => {
    host.setDraft(key, value);
    host.clearProblem();
  };

  async function addFolder() {
    set(keys.repo, '');
    await tick();
    folder?.focus();
  }

  const base64 = (chosen: File) =>
    new Promise<string>((resolve, reject) => {
      const reader = new FileReader();
      reader.onload = () => resolve(String(reader.result).split(',')[1] ?? '');
      reader.onerror = () => reject(reader.error);
      reader.readAsDataURL(chosen);
    });
  async function chose(input: HTMLInputElement) {
    const chosen = input.files?.[0];
    input.value = '';
    if (!chosen) return;
    unreadable = '';
    const limit = app.device.role === 'engine' ? MOST : FROM_AFAR;
    if (!/\.(pdf|txt|md)$/i.test(chosen.name)) unreadable = 'It can read a PDF, .txt or .md file.';
    else if (chosen.size > limit) {
      unreadable =
        app.device.role === 'engine'
          ? 'That file is too large.'
          : 'That file is too large to send from this device. Add it on your Mac.';
    } else {
      try {
        set(keys.file, JSON.stringify({ name: chosen.name, data: await base64(chosen) }));
      } catch {
        unreadable = 'That file could not be read.';
      }
    }
  }
</script>

<div class="r-box">
  <textarea
    class="field"
    id="resume-tell"
    rows="3"
    data-first
    aria-label="Tell it about your work"
    aria-invalid={invalid ? true : undefined}
    placeholder={prompt}
    value={text}
    use:grow={text}
    oninput={(e) => set(keys.text, e.currentTarget.value || undefined)}
  ></textarea>
  {#if invalid}<div class="err" role="alert" data-problem>{invalid}</div>{/if}
  {#if repo !== undefined}
    <div class="r-attached">
      <label class="grow">
        <span class="label">Folder on your Mac</span>
        <input class="field" autocomplete="off" autocapitalize="off" spellcheck="false" placeholder="~/Code/your-project" bind:this={folder} value={repo} oninput={(e) => set(keys.repo, e.currentTarget.value)} />
      </label>
      <button type="button" class="ibtn" aria-label="Remove the folder" title="Remove" onclick={() => set(keys.repo, undefined)}><Icon name="close" /></button>
    </div>
    <p class="sub">Claude reads the code and suggests highlights. Files that hold keys are left alone.</p>
  {/if}
  {#if file}
    <div class="r-attached r-file">
      <Icon name="clip" />
      <span class="grow">{fileName}</span>
      <button type="button" class="ibtn" aria-label="Remove {fileName}" title="Remove" onclick={() => set(keys.file, undefined)}><Icon name="close" /></button>
    </div>
  {/if}
  {#if unreadable}<p class="err" role="alert">{unreadable}</p>{/if}
  <div class="r-adds">
    {#if repo === undefined && (app.engine?.platform ?? 'macos') === 'macos'}
      <button type="button" class="btn plain" onclick={addFolder}>Add a folder</button>
    {/if}
    {#if !file}
      <button type="button" class="btn plain" onclick={() => chooser?.click()}>Add a file</button>
    {/if}
  </div>
  <input class="sr" type="file" accept=".pdf,.txt,.md,application/pdf,text/plain,text/markdown" tabindex="-1" aria-label="File to read" bind:this={chooser} onchange={(e) => chose(e.currentTarget)} />
</div>
