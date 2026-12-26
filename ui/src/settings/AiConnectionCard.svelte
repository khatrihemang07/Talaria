<script lang="ts">
  import type { AiConnection } from '../lib/client/bindings';
  import { TOOL_NAMES } from '../shell/ai.svelte';
  import { useApp } from '../shell/store.svelte';

  let {
    connection,
    ontest,
    ondefault,
    onedit,
    onremove,
  }: {
    connection: AiConnection;
    ontest: () => void;
    ondefault: () => void;
    onedit: () => void;
    onremove: () => void;
  } = $props();
  const app = useApp();

  const status = $derived(connection.status);
  const busy = $derived(status.state === 'testing');
  const line = $derived.by(() => {
    const t = connection.target;
    if (t.kind === 'endpoint') return `OpenAI-compatible endpoint: ${t.address}`;
    return [
      TOOL_NAMES[t.tool],
      t.token_file ? 'different account' : null,
      t.model ? `model ${t.model}` : null,
    ]
      .filter(Boolean)
      .join(', ');
  });
  const titled = $derived(`ai-${connection.id}`);
</script>

<div class="conn" role="group" aria-labelledby={titled}>
  <div class="ch">
    <div class="l">
      <h3><span id={titled}>{connection.name}</span>{#if connection.isDefault}<span class="mark-default">Default</span>{/if}</h3>
      <div class="sub">{line}</div>
    </div>
    <div class="actions">
      <button type="button" class="btn" data-ai="test-{connection.id}" disabled={app.offline} aria-disabled={busy || undefined} onclick={() => !busy && ontest()}>
        {#if busy}<span class="spin" aria-hidden="true"></span>{/if}
        {busy ? 'Testing' : status.state === 'failed' ? 'Retry' : 'Test'}
      </button>
      {#if !connection.isDefault}
        <button type="button" class="btn" disabled={app.offline} onclick={ondefault}>Make default</button>
      {/if}
      <button type="button" class="btn" data-ai="edit-{connection.id}" aria-label="Edit {connection.name}" disabled={app.offline} onclick={onedit}>Edit</button>
      <button type="button" class="btn danger" aria-label="Remove {connection.name}" disabled={app.offline} onclick={onremove}>Remove</button>
    </div>
  </div>
  <div aria-live="polite">
    {#if status.state === 'failed'}<div class="err">{status.reason}</div>
    {:else if status.state === 'working'}<div class="okt">Working</div>
    {:else}<div class="sub">{busy ? 'Testing the connection' : 'Not tested'}</div>{/if}
  </div>
</div>
