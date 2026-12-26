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
  // Buttons, because a phone's browser never opens a field's own list of suggestions.
  const MOST_OFFERED = 8;
  const offered = $derived.by(() => {
    const typed = form.endpointModel.trim().toLowerCase();
    if (ai.models.some((m) => m.toLowerCase() === typed)) return [];
    return ai.models.filter((m) => m.toLowerCase().includes(typed));
  });
  /** Keeps the offers above a phone's keyboard, which opens after the field has the focus. */
  function inSight(offers: HTMLElement) {
    const field = element?.querySelector<HTMLElement>('#ai-model');
    const show = () => {
      if (document.activeElement === field) offers.scrollIntoView?.({ block: 'nearest' });
    };
    // After the keyboard's own scrolling to the field.
    let timer: ReturnType<typeof setTimeout>;
    const soon = () => {
      clearTimeout(timer);
      timer = setTimeout(show, 150);
    };
    soon();
    const views = [window, window.visualViewport];
    field?.addEventListener('focus', soon);
    field?.addEventListener('input', soon);
    for (const view of views) view?.addEventListener('resize', soon);
    return () => {
      clearTimeout(timer);
      field?.removeEventListener('focus', soon);
      field?.removeEventListener('input', soon);
      for (const view of views) view?.removeEventListener('resize', soon);
    };
  }
  function pick(model: string) {
    form.endpointModel = model;
    clear('model');
    // The button pressed goes away; its field takes the focus, without the keyboard on a phone.
    if (app.keyHints) element?.querySelector<HTMLElement>('#ai-model')?.focus();
    else element?.querySelector<HTMLElement>('[type="submit"]')?.focus({ preventScroll: true });
  }
  /** On a touch keyboard Enter says Next, so it moves on. With a real one it sends the form. */
  function moveOn(event: KeyboardEvent) {
    const from = event.target as HTMLElement;
    if (event.key !== 'Enter' || event.isComposing || app.keyHints) return;
    if (from.getAttribute('enterkeyhint') !== 'next') return;
    event.preventDefault();
    const fields = [...(element?.querySelectorAll<HTMLInputElement>('input.field') ?? [])];
    fields.slice(fields.indexOf(from as HTMLInputElement) + 1).find((x) => !x.disabled)?.focus();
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

<!-- svelte-ignore a11y_no_noninteractive_element_interactions (Enter in its fields, which are interactive) -->
<form class="form" novalidate bind:this={element} onsubmit={submit} onkeydown={moveOn}>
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
    <input class="field" id="ai-name" maxlength="60" autocomplete="off" enterkeyhint="next" aria-invalid={form.errors.name ? true : undefined} aria-describedby={form.errors.name ? 'ai-name-err' : undefined} value={ai.nameIn(form)} oninput={(e) => { form.name = e.currentTarget.value; form.named = true; clear('name'); }} />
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
      <input class="field" id="ai-model" autocapitalize="off" autocomplete="off" spellcheck="false" enterkeyhint="done" aria-invalid={form.errors.model ? true : undefined} aria-describedby={form.errors.model ? 'ai-model-err' : undefined} value={form.endpointModel} oninput={(e) => { form.endpointModel = e.currentTarget.value; clear('model'); }} />
      {@render error('model')}
      {#if offered.length}
        <div class="offers" role="group" aria-label="Models this endpoint offers" {@attach inSight}>
          {#each offered.slice(0, MOST_OFFERED) as model (model)}
            <button type="button" class="chip" onclick={() => pick(model)}>{model}</button>
          {/each}
          {#if offered.length > MOST_OFFERED}<small>Type to find {offered.length - MOST_OFFERED} more</small>{/if}
        </div>
      {/if}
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
