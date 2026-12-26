<!-- Connect to your Mac: what a device that is not connected shows instead of Home. -->
<script lang="ts">
  import { tick } from 'svelte';
  import Icon from '../lib/design/Icon.svelte';
  import { messageOf, useApp } from './store.svelte';

  const app = useApp();
  const pair = app.client.pair;
  const web = $derived(app.device.platform === 'web');
  const from = $derived(app.device.engineName ?? 'your Mac');
  const STEPS = [
    'Open Talaria on your Mac',
    'Go to Settings, then Devices',
    'Choose Add a device',
    'Scan the code it shows',
  ];

  let typing = $state(false);
  let address = $state('');
  let code = $state('');
  let busy = $state<'scan' | 'code' | null>(null);
  /** What went wrong, and which field it is about. */
  let problem = $state.raw<{ text: string; field: 'address' | 'code' | null } | null>(
    app.pairFailed ? { text: app.pairFailed, field: 'code' } : null,
  );
  let fields = $state<Record<string, HTMLInputElement>>({});

  function refuse(text: string, field: 'address' | 'code' | null) {
    problem = { text, field };
    if (field) fields[field]?.focus();
  }

  async function run(how: 'scan' | 'code', connect: () => Promise<unknown>) {
    busy = how;
    problem = null;
    try {
      await connect();
      app.connecting = false;
      app.pairFailed = null;
      await app.refresh();
      await tick();
      // The screen that was typed in has gone.
      if (document.activeElement === document.body) {
        document.querySelector<HTMLElement>('[data-places] [aria-current="page"]')?.focus();
      }
    } catch (error) {
      refuse(messageOf(error), how === 'code' ? 'code' : null);
    }
    busy = null;
  }

  function submit(event: SubmitEvent) {
    event.preventDefault();
    if (busy || !pair) return;
    const digits = code.replace(/[\s-]/g, '');
    if (!web && !address.trim()) return refuse('Enter the address shown on your Mac.', 'address');
    if (!/^\d{8}$/.test(digits)) return refuse('The code has 8 digits.', 'code');
    void run('code', () => pair.code(web ? null : address.trim(), digits));
  }

  async function toggle() {
    typing = !typing;
    problem = null;
    await tick();
    if (typing) fields.address?.focus();
  }
</script>

{#snippet typed()}
  <form class="form pairform" novalidate onsubmit={submit}>
    {#if !web}
      <div>
        <label class="label" for="c-address">Address</label>
        <input class="field" id="c-address" autocapitalize="off" autocomplete="off" spellcheck="false" placeholder="sams-macbook.local" bind:value={address} bind:this={fields.address} aria-invalid={problem?.field === 'address' || undefined} />
      </div>
    {/if}
    <div>
      <label class="label" for="c-code">Code</label>
      <input class="field" id="c-code" inputmode="numeric" autocomplete="off" placeholder="8 digits" bind:value={code} bind:this={fields.code} aria-invalid={problem?.field === 'code' || undefined} />
    </div>
    {#if problem}<div class="err" role="alert">{problem.text}</div>{/if}
    <div class="actions">
      <button type="submit" class="btn primary" disabled={busy !== null}>
        {#if busy === 'code'}<span class="spin" aria-hidden="true"></span>Connecting{:else}Connect{/if}
      </button>
    </div>
  </form>
{/snippet}

{#if !pair || !(app.device.canPair || app.connecting)}
  <div class="empty">
    <h2>This {app.noun} has no engine</h2>
    <p>
      Talaria’s engine runs on a Mac, which holds your data and does the work. Connecting this {app.noun}
      to it is not available here.
    </p>
  </div>
{:else}
  <div class="empty">
    <h2>Connect to your Mac</h2>
    {#if app.device.removed}
      <p role="status">This device was removed from {from}.{web ? '' : ' Its saved copy has been erased.'}</p>
    {/if}
    {#if web}
      <p>On your Mac, open Talaria, then Settings, Devices, Add a device. Scan the code with the camera, or type its 8 digits here.</p>
      {@render typed()}
    {:else}
      <p>Talaria runs on your Mac, which holds your data and does the work.</p>
      <ol class="steps list">
        {#each STEPS as step, i (step)}<li><i aria-hidden="true">{i + 1}</i><span>{step}</span></li>{/each}
      </ol>
      <div class="actions">
        <button type="button" class="btn primary" disabled={busy !== null} onclick={() => run('scan', () => pair.scan())}>
          {#if busy === 'scan'}<span class="spin" aria-hidden="true"></span>Connecting{:else}<Icon name="scan" />Scan the code{/if}
        </button>
        <button type="button" class="btn plain" aria-expanded={typing} onclick={toggle}>{typing ? 'Hide typing' : 'Type it instead'}</button>
        {#if app.connecting && app.device.role === 'samples'}
          <button type="button" class="btn plain" onclick={() => (app.connecting = false)}>Keep using samples</button>
        {/if}
      </div>
      {#if typing}
        {@render typed()}
      {:else if problem}
        <div class="err" role="alert">{problem.text}</div>
      {/if}
    {/if}
  </div>
{/if}
