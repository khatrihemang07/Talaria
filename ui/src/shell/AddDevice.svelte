<!-- A code for a new device: scanned by a phone, or read and typed. -->
<script lang="ts">
  import { onMount } from 'svelte';
  import type { BrowserAccess } from '../lib/client/bindings';
  import Segmented from '../lib/design/Segmented.svelte';
  import Dialog from './Dialog.svelte';
  import { type Layer, useApp } from './store.svelte';

  let { layer }: { layer: Layer } = $props();
  const app = useApp();
  const devices = app.devices;

  const KINDS = [
    { value: 'android', label: 'Android phone' },
    { value: 'browser', label: 'iPad or browser' },
  ];
  const PROBLEMS: Record<Exclude<BrowserAccess['state'], 'ready'>, [string, string]> = {
    off: [
      'Browser access is off',
      'Turn it on to use Talaria in a browser. Talaria then gets its own private address on your Tailscale network.',
    ],
    not_installed: [
      'Needs Tailscale',
      'Tailscale is not installed on this Mac. Install it here and on the other device, signed in to the same account.',
    ],
    signed_out: [
      'Needs Tailscale',
      'Tailscale is installed but signed out on this Mac. Open it and sign in.',
    ],
    no_certificates: [
      'Needs HTTPS certificates',
      'Tailscale is ready, but certificates are off for your network. Turn them on in Tailscale’s DNS settings.',
    ],
    port_in_use: [
      'Tailscale is already in use',
      'Something else is being served on the address Talaria would use. Stop it, then try again.',
    ],
    failed: ['Browser access could not start', 'Check that Tailscale is running, then try again.'],
  };

  const browser = $derived(devices.view?.browser);
  const problem = $derived(
    devices.kind === 'browser' && browser && browser.state !== 'ready'
      ? PROBLEMS[browser.state]
      : null,
  );
  const code = $derived(
    devices.view?.pairing?.kind === devices.kind ? devices.view.pairing : null,
  );
  const ranOut = $derived(devices.until > 0 && devices.secondsLeft === 0);
  /** Ended before its time: three wrong tries, or another device asked for a new one. */
  const ended = $derived(!ranOut && devices.until > 0 && !code);
  const phone = $derived(devices.kind === 'android');
  const left = $derived(
    `Works for ${Math.floor(devices.secondsLeft / 60)}:${String(devices.secondsLeft % 60).padStart(2, '0')}`,
  );

  onMount(() => {
    const timer = setInterval(() => {
      devices.now = Date.now();
    }, 250);
    return () => clearInterval(timer);
  });
</script>

<Dialog {layer} kind="confirm adddlg" label="Add a device" initial="[aria-checked='true']">
  <h2>Add a device</h2>
  <Segmented label="Device" options={KINDS} value={devices.kind} disabled={app.offline} onchange={(v) => devices.start(v === 'browser' ? 'browser' : 'android')} />
  {#if problem}
    <div class="codebox need">
      <b>{problem[0]}</b>
      <p class="sub">{problem[1]}</p>
      <button type="button" class="btn primary" disabled={app.offline} onclick={() => devices.setBrowser(true)}>
        {browser?.state === 'off' ? 'Turn on' : 'Try again'}
      </button>
    </div>
  {:else if ranOut || ended}
    <div class="codebox need" role="status">
      <b>{ranOut ? 'This code has run out' : 'This code no longer works'}</b>
      <p class="sub">Codes work once, for two minutes, and stop after three wrong tries.</p>
      <button type="button" class="btn primary" disabled={app.offline} onclick={() => devices.start(devices.kind)}>New code</button>
    </div>
  {:else if code}
    <div class="codebox">
      <div class="qr" role="img" aria-label="Pairing code to scan">
        <svg viewBox="-3 -3 {code.qrSize + 6} {code.qrSize + 6}" shape-rendering="crispEdges" aria-hidden="true"><path d={code.qr} /></svg>
      </div>
      <div class="codetext">
        <p>{phone ? 'Open Talaria on the phone, choose Scan, and point it at this code.' : 'Point the iPad’s camera at this code and tap the link. Tailscale must be on.'}</p>
        <div>
          <span class="label">{phone ? 'Cannot scan? Type these on the phone' : 'Cannot scan? Open this address and type the code'}</span>
          <dl class="dl">
            <dt>Address</dt><dd class="sel">{code.address}</dd>
            <dt>Code</dt><dd class="sel big">{code.code}</dd>
          </dl>
        </div>
        <p class="sub">{left}</p>
      </div>
    </div>
  {:else}
    <div class="codebox"><p class="sub" role="status">{devices.failed || 'Preparing a code'}</p></div>
  {/if}
  <p class="sub">A paired device can do everything {app.remote ? app.engineName : 'this Mac'} can, until you remove it.</p>
  <div class="actions">
    <button type="button" class="btn" onclick={() => app.close(layer)}>Cancel</button>
  </div>
</Dialog>
