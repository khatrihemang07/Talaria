<script lang="ts">
  import type { AiConnection } from '../lib/client/bindings';
  import { TOOL_NAMES } from '../shell/ai.svelte';
  import { useApp } from '../shell/store.svelte';

  let {
    connection,
    ontest,
    ondefault,
    onedit,
  }: {
    connection: AiConnection;
    ontest: () => void;
    ondefault: () => void;
    onedit: () => void;
  } = $props();
  const app = useApp();

  const status = $derived(connection.status);
  const busy = $derived(status.state === 'testing');
  const line = $derived.by(() => {
    const t = connection.target;
    if (t.kind === 'endpoint') return `OpenAI-compatible endpoint: ${t.address}`;
    const tool = TOOL_NAMES[t.tool];
    const words = [
      // Not said again under a name that already says it.
      connection.name.toLowerCase().includes(tool.toLowerCase()) ? null : tool,
      t.token_file ? 'different account' : null,
      t.model ? `model ${t.model}` : null,
    ]
      .filter(Boolean)
      .join(', ');
    return words.charAt(0).toUpperCase() + words.slice(1);
  });
  const titled = $derived(`ai-${connection.id}`);
  const testing = $derived(busy ? 'Testing' : status.state === 'failed' ? 'Retry' : 'Test');
</script>

<div class="conn" role="group" aria-labelledby={titled}>
  <div class="ch">
    <div class="l">
      <h3><span id={titled}>{connection.name}</span>{#if connection.isDefault}<span class="mark-default">Default</span>{/if}</h3>
      {#if line}<div class="sub">{line}</div>{/if}
      <div aria-live="polite">
        {#if status.state === 'failed'}<div class="err">{status.reason}</div>
        {:else if status.state === 'working'}<div class="okt">Working</div>
        {:else}<div class="sub">{busy ? 'Testing the connection' : 'Not tested'}</div>{/if}
      </div>
    </div>
    <div class="actions">
      <button type="button" class="btn" data-ai="test-{connection.id}" aria-label="{testing} {connection.name}" disabled={app.offline} aria-disabled={busy || undefined} onclick={() => !busy && ontest()}>
        {#if busy}<span class="spin" aria-hidden="true"></span>{/if}
        {testing}
      </button>
      {#if !connection.isDefault}
        <button type="button" class="btn" aria-label="Make default: {connection.name}" disabled={app.offline} onclick={ondefault}>Make default</button>
      {/if}
      <button type="button" class="btn plain" data-ai="edit-{connection.id}" aria-label="Edit {connection.name}" disabled={app.offline} onclick={onedit}>Edit</button>
    </div>
  </div>
</div>
