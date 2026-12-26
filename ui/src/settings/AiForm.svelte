<script lang="ts">
  import { onMount, tick } from 'svelte';
  import type { AiTool } from '../lib/client/bindings';
  import Segmented from '../lib/design/Segmented.svelte';
  import { type AiField, TOOL_NAMES } from '../shell/ai.svelte';
  import { useApp } from '../shell/store.svelte';

  let {
    onsaved,
    oncancel,
    onremove,
  }: {
    onsaved: (id: string) => void;
    oncancel: () => void;
    /** Only when a connection is being edited. */
    onremove?: () => void;
  } = $props();
  const app = useApp();
  const ai = app.ai;
  const form = $derived(ai.form!);
  const view = $derived(ai.view!);
  const KINDS = [
    { value: 'endpoint', label: 'Endpoint' },
    { value: 'tool', label: 'Local command' },
  ];
  const TOOLS = Object.entries(TOOL_NAMES).map(([value, label]) => ({ value, label }));
  let element = $state<HTMLFormElement>();
  const hasKey = $derived(!!ai.editing?.hasKey);

  onMount(() => {
    // A redraw for a new window size must not take the focus from where it is.
    if (!document.activeElement || document.activeElement === document.body || !form.named)
      element?.querySelector<HTMLElement>('#ai-name')?.focus();
  });

  function kind(value: string) {
    form.kind = value as 'endpoint' | 'tool';
    form.errors = {};
  }
  const clear = (field: AiField) => delete form.errors[field];

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    const id = await ai.save();
    if (id) return onsaved(id);
    await tick();
    const wrong = element?.querySelector<HTMLElement>('[aria-invalid="true"]');
    wrong?.focus({ preventScroll: true });
    // With its label, which focusing alone can leave under the header.
    wrong?.parentElement?.scrollIntoView({ block: 'nearest' });
  }
</script>

{#snippet error(field: AiField)}
  {#if form.errors[field]}<div class="err" id="ai-{field}-err" role="alert">{form.errors[field]}</div>{/if}
{/snippet}

<form class="form" novalidate bind:this={element} onsubmit={submit}>
  {#if view.tools}
    <Segmented label="Kind" options={KINDS} value={form.kind} onchange={kind} />
  {/if}
  {#if form.kind === 'tool'}
    <div>
      <span class="label" aria-hidden="true">Tool</span>
      <Segmented label="Tool" options={TOOLS} value={form.tool} onchange={(v) => (form.tool = v as AiTool)} />
    </div>
  {/if}
  <div>
    <label class="label" for="ai-name">Name</label>
    <input class="field" id="ai-name" autocomplete="off" enterkeyhint="next" aria-invalid={form.errors.name ? true : undefined} aria-describedby={form.errors.name ? 'ai-name-err' : undefined} value={ai.nameIn(form)} oninput={(e) => { form.name = e.currentTarget.value; form.named = true; clear('name'); }} />
    {@render error('name')}
  </div>
  {#if form.kind === 'endpoint'}
    <div>
      <label class="label" for="ai-address">Endpoint address</label>
      <input class="field" id="ai-address" type="text" inputmode="url" autocapitalize="off" autocomplete="off" spellcheck="false" enterkeyhint="next" placeholder="https://example.com/v1" aria-invalid={form.errors.address ? true : undefined} aria-describedby={form.errors.address ? 'ai-address-err' : undefined} value={form.address} oninput={(e) => { form.address = e.currentTarget.value; clear('address'); clear('key'); }} onchange={() => ai.askModels()} />
      {@render error('address')}
    </div>
    <div>
      <label class="label" for="ai-key">API key</label>
      <input class="field" id="ai-key" type="password" autocapitalize="off" autocomplete="new-password" spellcheck="false" enterkeyhint="next" placeholder={hasKey && !ai.moved ? 'A key is saved' : ''} disabled={form.removeKey} aria-invalid={form.errors.key ? true : undefined} aria-describedby={form.errors.key ? 'ai-key-err' : hasKey ? 'ai-key-help' : undefined} value={form.key} oninput={(e) => { form.key = e.currentTarget.value; clear('key'); }} onchange={() => ai.askModels()} />
      {@render error('key')}
      {#if hasKey}
        <small id="ai-key-help">{ai.moved ? 'The address changed. Enter the key again, or remove it.' : 'Leave it empty to keep the saved key.'}</small>
        <label class="check">
          <input type="checkbox" checked={form.removeKey} onchange={(e) => { form.removeKey = e.currentTarget.checked; form.key = ''; clear('key'); }} />
          Remove the saved key
        </label>
      {/if}
    </div>
    <div>
      <label class="label" for="ai-model">Model</label>
      <input class="field" id="ai-model" list="ai-models" autocapitalize="off" autocomplete="off" spellcheck="false" enterkeyhint="done" aria-invalid={form.errors.model ? true : undefined} aria-describedby={form.errors.model ? 'ai-model-err' : undefined} value={form.endpointModel} oninput={(e) => { form.endpointModel = e.currentTarget.value; clear('model'); }} />
      <datalist id="ai-models">
        {#each ai.models as model (model)}<option value={model}></option>{/each}
      </datalist>
      {@render error('model')}
    </div>
  {:else}
    <div>
      <label class="label" for="ai-model">Model</label>
      <input class="field" id="ai-model" autocapitalize="off" autocomplete="off" spellcheck="false" enterkeyhint="done" placeholder="The tool’s own choice" aria-invalid={form.errors.model ? true : undefined} aria-describedby={form.errors.model ? 'ai-model-err' : undefined} value={form.toolModel} oninput={(e) => { form.toolModel = e.currentTarget.value; clear('model'); }} />
      {@render error('model')}
    </div>
    {#if form.tool === 'claude'}
      <label class="check">
        <input type="checkbox" checked={form.account} onchange={(e) => { form.account = e.currentTarget.checked; clear('token'); }} />
        Use a different account
      </label>
      {#if form.account}
        <div>
          <label class="label" for="ai-token">Token file</label>
          <input class="field" id="ai-token" autocapitalize="off" autocomplete="off" spellcheck="false" enterkeyhint="done" placeholder="~/.config/claude/token" aria-invalid={form.errors.token ? true : undefined} aria-describedby={form.errors.token ? 'ai-token-err ai-token-help' : 'ai-token-help'} value={form.tokenFile} oninput={(e) => { form.tokenFile = e.currentTarget.value; clear('token'); }} />
          {@render error('token')}
          <small id="ai-token-help">Talaria keeps only where the file is, never what is in it.</small>
        </div>
      {/if}
    {/if}
  {/if}
  <div class="actions">
    <button type="submit" class="btn primary" disabled={app.offline} aria-disabled={form.saving || undefined}>
      {#if form.saving}<span class="spin" aria-hidden="true"></span>{/if}
      {form.id ? 'Save and test' : 'Add and test'}
    </button>
    <button type="button" class="btn" onclick={oncancel}>Cancel</button>
    {#if onremove && ai.editing}
      <button type="button" class="btn danger apart" aria-label="Remove {ai.editing.name}" disabled={app.offline} onclick={onremove}>Remove</button>
    {/if}
  </div>
</form>
