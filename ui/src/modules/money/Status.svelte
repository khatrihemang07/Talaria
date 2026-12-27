<!-- Above every place: what waits for the user, what is being sent and read, what failed. -->
<script lang="ts">
  import { tick } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import { useApp } from '../../shell/store.svelte';
  import { type MoneyData, stopId } from './adapter';
  import { plural } from './format';
  import { uploadsOf } from './uploads.svelte';

  let { host }: { host: ScreenHost } = $props();
  const app = useApp();
  const overview = $derived(host.data<MoneyData>().overview!);
  const reading = $derived(overview.reading);
  const uploads = $derived(uploadsOf(app));
  const stops = $derived(overview.stops);
  const reader = $derived(overview.reader);
  const ICONS = { password: 'lock', account: 'card', figures: 'warn' } as const;
  const VERBS = { password: 'Enter password', account: 'Look', figures: 'See figures' } as const;
  const share = $derived((reading.done / (reading.done + reading.waiting + 1)) * 100);

  let failed = $state<HTMLElement>();
  // The button pressed goes with its file: the next one takes the keyboard.
  async function dismiss(e: MouseEvent, leaveOut: () => unknown) {
    const at = [...(failed?.querySelectorAll('button') ?? [])].indexOf(e.currentTarget as HTMLButtonElement);
    await leaveOut();
    await tick();
    const buttons = failed?.querySelectorAll('button');
    buttons?.[Math.min(at, buttons.length - 1)]?.focus();
  }
</script>

{#if reader.state !== 'ready'}
  <div class="tx-note surface" role="status">
    <span class="ic" aria-hidden="true">{#if reader.state === 'setting_up'}<span class="spin"></span>{:else}<Icon name="warn" />{/if}</span>
    <span class="grow">
      <b>{reader.state === 'setting_up' ? 'Setting up the statement reader' : 'The statement reader could not be set up'}</b>
      <small>{reader.state === 'setting_up' ? 'This needs the internet once. Files you add wait for it.' : reader.reason}</small>
    </span>
    {#if reader.state === 'failed'}
      <button type="button" class="btn" disabled={host.off} onclick={() => host.act('set_up_again', null)}>Try again</button>
    {/if}
  </div>
{/if}

{#if uploads.sending}
  {@const s = uploads.sending}
  <div class="tx-note surface" role="status">
    <span class="ic" aria-hidden="true"><span class="spin"></span></span>
    <span class="grow">
      <b>Sending {s.file}</b>
      <small>Part {s.part} of {s.parts}{s.left ? `. ${plural(s.left, 'file')} after this one.` : ''}</small>
    </span>
  </div>
{/if}

{#if reading.now}
  <div class="tx-note surface" role="status">
    <span class="ic" aria-hidden="true"><span class="spin"></span></span>
    <span class="grow">
      <b>Reading {reading.now}</b>
      <small>{reading.waiting ? `${plural(reading.waiting, 'file')} left after this one.` : 'This is the last one.'}{reading.done ? ` ${reading.done} read so far.` : ''}</small>
      <span class="prog" aria-hidden="true"><i style:width="{share}%"></i></span>
    </span>
  </div>
{/if}

{#if uploads.refused.length || reading.failed.length}
  <ul bind:this={failed} class="tx-failed surface" aria-label="Files that could not be added">
    {#each uploads.refused as f (f.key)}
      <li>
        <span class="ic" aria-hidden="true"><Icon name="warn" /></span>
        <span class="grow"><b>{f.file}</b><small>{f.reason}</small></span>
        <button type="button" class="btn" aria-label="Dismiss {f.file}" onclick={(e) => dismiss(e, () => (uploads.refused = uploads.refused.filter((x) => x.key !== f.key)))}>Dismiss</button>
      </li>
    {/each}
    {#each reading.failed as f (f.id)}
      <li>
        <span class="ic" aria-hidden="true"><Icon name="warn" /></span>
        <span class="grow"><b>{f.file}</b><small>{f.reason}</small></span>
        <button type="button" class="btn" aria-label="Dismiss {f.file}" disabled={host.off} onclick={(e) => dismiss(e, () => host.act('leave_out', { id: f.id }))}>Dismiss</button>
      </li>
    {/each}
  </ul>
{/if}

{#if stops.length}
  <div class="tx-stops">
    {#each stops as stop (stop.id)}
      <div class="item tx-note surface" data-key="money:{stopId(stop.id)}" data-list="all">
        <span class="ic warn" aria-hidden="true"><Icon name={ICONS[stop.kind]} /></span>
        <span class="grow"><b>{stop.title}</b><small>{stop.detail}</small></span>
        <button type="button" class="btn hit" aria-haspopup="dialog" aria-label="{VERBS[stop.kind]}: {stop.title}, {stop.detail}" onclick={() => host.open(stopId(stop.id), { keys: () => stops.map((s) => stopId(s.id)) })}>{VERBS[stop.kind]}</button>
      </div>
    {/each}
  </div>
{/if}
