<!-- Above every place: what waits for the user, what is being sent and read, what failed. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import { useApp } from '../../shell/store.svelte';
  import type { MoneyData } from './adapter';
  import FailedList from './FailedList.svelte';
  import FailedPanel from './FailedPanel.svelte';
  import { plural } from './format';
  import { fetching } from './mail-words';
  import { reading as asking } from './reading.svelte';
  import { uploadsOf } from './uploads.svelte';
  import type { MoneyMail } from './types';
  import Waiting from './Waiting.svelte';

  let { host }: { host: ScreenHost } = $props();
  const app = useApp();
  const overview = $derived(host.data<MoneyData>().overview!);
  const reading = $derived(overview.reading);
  const uploads = $derived(uploadsOf(app));
  const stops = $derived(overview.stops);
  const reader = $derived(overview.reader);
  // Only while the link is on is there anything to ask of it.
  const asked = asking<MoneyMail>(
    () => (overview.fromMail ? 'mail' : null),
    () => host.data(),
    () => host.query('mail', null),
  );
  const fromMail = $derived(overview.fromMail && asked.value?.busy === 'fetching' ? asked.value : null);
  $effect(() => {
    if (!fromMail || host.off) return;
    const timer = setInterval(() => void app.refresh(), 2000);
    return () => clearInterval(timer);
  });
  const share = $derived((reading.done / (reading.done + reading.waiting + 1)) * 100);
  const bad = $derived(uploads.refused.length + reading.failed.length);
  const see = () =>
    host.panel({ kind: 'modal', label: 'Files that could not be added', component: FailedPanel });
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

{#if fromMail}
  <div class="tx-note surface" role="status">
    <span class="ic" aria-hidden="true"><span class="spin"></span></span>
    <span class="grow">
      <b>Getting statements from Mail</b>
      <small>{fetching(fromMail)}</small>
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

{#if bad === 1}
  <FailedList {host} />
{:else if bad}
  <div class="tx-note surface" role="status">
    <span class="ic warn" aria-hidden="true"><Icon name="warn" /></span>
    <span class="grow">
      <b>{bad} files could not be added</b>
      <small>Each says why.</small>
    </span>
    <button type="button" class="btn" aria-haspopup="dialog" onclick={see}>See them</button>
  </div>
{/if}

{#if stops.length}
  <Waiting {stops} {host} />
{/if}
