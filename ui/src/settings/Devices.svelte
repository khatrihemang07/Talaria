<script lang="ts">
  import { onMount } from 'svelte';
  import type { PairedDevice } from '../lib/client/bindings';
  import Icon from '../lib/design/Icon.svelte';
  import Switch from '../lib/design/Switch.svelte';
  import { whenSeen } from '../shell/dates';
  import { SETTING } from '../shell/setting-names';
  import { PROBLEMS } from '../shell/tailscale';
  import { useApp } from '../shell/store.svelte';
  import { found } from './mark';
  import Row from './Row.svelte';

  const app = useApp();
  const devices = app.devices;
  const unconnected = $derived(app.device.role === 'none' || app.device.role === 'samples');
  /** While the Mac is away a list never read is still shown, as the Mac and what is off. */
  const view = $derived(
    devices.view ??
      (app.away
        ? { devices: [], browser: { enabled: false, state: 'off' as const, address: null } }
        : null),
  );
  const mac = $derived(app.isCompanion ? app.engineName : (app.engine?.deviceName ?? 'This Mac'));
  const link = $derived(app.away ? 'Not answering.' : app.unchecked ? 'Checking.' : app.isCompanion ? 'Connected.' : 'This device.');
  /** Whether it can do the work, and what it lacks. */
  const readiness = $derived.by(() => {
    const s = app.engine?.status;
    if (app.away) return '';
    if (s?.state !== 'missing') return 'Ready.';
    return `Not ready. Needs ${s.prerequisites.filter((p) => !p.met).map((p) => p.label).join(', ')}.`;
  });

  const seen = (d: PairedDevice) => {
    if (d.current) return 'This device';
    if (d.connected) return 'Connected now';
    return d.lastSeen ? `Last seen ${whenSeen(d.lastSeen)}` : 'Not seen yet';
  };
  const access = $derived.by(() => {
    const b = view?.browser;
    if (!b?.enabled) return 'For an iPad or another computer. Needs Tailscale.';
    if (b.state === 'ready') return `Private address on your Tailscale network: ${b.address}`;
    return PROBLEMS[b.state][1];
  });

  function connect() {
    app.closeAll();
    app.connecting = true;
    app.screen = 'home';
  }

  onMount(() => {
    if (!unconnected) void devices.load();
  });
</script>

{#if unconnected}
  <div class="group">
    <div class="set">
      <span class="tile grey" aria-hidden="true"><Icon name="phone" /></span>
      <div class="l">
        <b>This {app.noun}</b>
        <small>{app.device.role === 'samples' ? 'Using its own sample data.' : 'Not connected to a Mac.'}</small>
      </div>
    </div>
  </div>
  {#if app.client.pair}
    <div class="group">
      <Row name={SETTING.yourMac} help={app.device.role === 'samples' ? `Use the Sandbox on your Mac instead of this ${app.noun}’s samples.` : 'Your data and the work stay on the Mac.'} quiet>
        {#snippet control()}
          <button type="button" class="btn" onclick={connect}>Connect</button>
        {/snippet}
      </Row>
    </div>
  {/if}
{:else}
  {#if app.explains}<p class="sub" role="status">{app.offlineReason}</p>{/if}
  <div class="group">
    <div class="set" data-set={SETTING.engine} {@attach found(app, SETTING.engine)}>
      <span class="tile grey" aria-hidden="true"><Icon name="mac" /></span>
      <div class="l"><b>{mac}</b><small>The engine. {link} {readiness}</small></div>
    </div>
    {#each view?.devices ?? [] as d (d.id)}
      <div class="set device">
        <span class="tile grey" aria-hidden="true"><Icon name={d.kind === 'android' ? 'phone' : 'tablet'} /></span>
        <div class="l"><b>{d.name}</b><small>{d.kind === 'android' ? 'Android phone' : 'Browser'}. {seen(d)}</small></div>
        <button type="button" class="btn danger" aria-label="Remove {d.name}" data-f="remove-{d.id}" disabled={app.offline} onclick={() => devices.remove(d)}>Remove</button>
      </div>
    {/each}
  </div>
  {#if view}
  <div class="group">
    <div class="set" data-set={SETTING.addDevice}>
      <div class="l">
        <b>{view.devices.length ? 'Add another device' : 'Use Talaria on your phone or iPad'}</b>
        <small>Devices see and change what is on {app.isCompanion ? mac : 'this Mac'} while it is awake.</small>
      </div>
      <button type="button" class="btn" class:primary={!view.devices.length} data-f="adddevice" disabled={app.offline} onclick={() => devices.add()}>Add a device</button>
    </div>
  </div>
  <div class="group">
    <Row name={SETTING.browser} help={access} quiet>
      {#snippet control()}
        <Switch label="Browser access" checked={view.browser.enabled} disabled={app.offline} onchange={(v) => devices.setBrowser(v)} />
      {/snippet}
    </Row>
  </div>
  {:else if devices.failed}
    <p class="quiet">{devices.failed}</p>
  {:else}
    <p class="quiet" role="status">Looking for your devices</p>
  {/if}
{/if}
