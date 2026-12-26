<!-- The Google account: connecting it, how it is, and taking it away. -->
<script lang="ts">
  import { tick } from 'svelte';
  import { openLink } from '../../lib/client/open-link';
  import { SETTING } from '../../shell/setting-names';
  import { whenSeen } from '../../shell/dates';
  import { messageOf, useApp } from '../../shell/store.svelte';
  import { acts, type MailData } from './adapter';

  const app = useApp();
  const box = $derived((app.moduleData('mail') as MailData).mailbox);
  const kind = $derived(box?.status.state);
  /** Connecting opens the engine's own browser, so it is started there. */
  const onMac = $derived(app.device.role === 'engine');
  const off = $derived(app.offline || app.locked('mail'));
  const CONSOLE = 'https://console.cloud.google.com/';
  /** Where the permission itself is ended, which disconnecting leaves to the user. */
  const PERMISSIONS = 'https://myaccount.google.com/permissions';

  let chooser = $state<HTMLInputElement>();
  let panel = $state<HTMLElement>();
  let refused = $state('');
  let working = $state(false);

  async function change(change: { name: string; input: unknown }) {
    refused = '';
    working = true;
    await app.attempt(
      async () => {
        await app.quietly('mail', change.name, change.input);
        await app.refresh();
      },
      (error) => {
        refused = messageOf(error);
        return true;
      },
    );
    working = false;
    // What was pressed may be gone: focus stays in the panel.
    await tick();
    const at = document.activeElement;
    if (at === document.body || (panel?.contains(at) && at?.matches('input')))
      panel?.querySelector<HTMLElement>('button:not(:disabled)')?.focus({ preventScroll: true });
  }

  async function chosen(input: HTMLInputElement) {
    const file = input.files?.[0];
    // So the same file can be chosen again. What is in it is never shown.
    const text = file ? await file.text() : null;
    input.value = '';
    if (text !== null) await change(acts.connect(text));
  }

  function disconnect(event: MouseEvent & { currentTarget: HTMLElement }) {
    // Not every browser focuses a pressed button, and Cancel comes back to what was focused.
    event.currentTarget.focus();
    app.confirm(
      'Disconnect Google account?',
      'This deletes the sign-in and the mail Talaria holds. Your mail in Gmail stays. Files you saved stay in Documents.',
      'Disconnect',
      () => void change(acts.disconnect()),
    );
  }
</script>

<div class="group google" data-set={SETTING.google} bind:this={panel}>
  <h3>Google account</h3>
  {#if !box}
    <p class="sub" role="status">{app.offline ? 'Shown when your Mac answers.' : 'Reading'}</p>
  {:else if kind === 'disconnected' || kind === 'signed_out'}
    {#if box.status.state === 'signed_out'}
      <p><b>Signed out</b>{#if box.address} of {box.address}{/if}. {box.status.reason}</p>
    {:else if box.status.state === 'disconnected' && box.status.reason}
      <p class="err" role="alert">{box.status.reason}</p>
    {/if}
    {#if onMac}
      <p class="sub">Talaria reads your mail through a Google project of your own. You make it once.</p>
      <ol class="steps">
        <li>
          Open <a href={CONSOLE} onclick={(e) => { e.preventDefault(); openLink(CONSOLE); }}>Google Cloud Console</a>
          and create a project.
        </li>
        <li>Under APIs and services, turn on the Gmail API.</li>
        <li>
          Set up the consent screen for external users, then publish the app. Left in testing, you
          would be signed out every seven days.
        </li>
        <li>Under Clients, create a client of type Desktop app and download its JSON file.</li>
        <li>Choose that file here. Google opens in your browser.</li>
        <li>
          Google warns that the app is not verified, because it is yours. Continue, and leave the
          Gmail permission ticked.
        </li>
      </ol>
      <div class="actions">
        <button type="button" class="btn primary" disabled={off || working} onclick={() => chooser?.click()}>
          Choose client file
        </button>
        <input class="sr" type="file" accept=".json,application/json" tabindex="-1" aria-label="Client file" bind:this={chooser} onchange={(e) => chosen(e.currentTarget)} />
        {#if kind === 'signed_out'}
          <button type="button" class="btn danger" disabled={off || working} onclick={disconnect}>Disconnect</button>
        {/if}
      </div>
    {:else}
      <p class="sub">Connect a Google account on your Mac, in Settings, Mail.</p>
      {#if kind === 'signed_out'}
        <div class="actions">
          <button type="button" class="btn danger" disabled={off || working} onclick={disconnect}>Disconnect</button>
        </div>
      {/if}
    {/if}
  {:else if kind === 'connecting'}
    <p role="status">{onMac ? 'Connecting. Finish signing in to Google in your browser.' : 'Your Mac is signing in to Google.'}</p>
    <div class="actions">
      <button type="button" class="btn" disabled={off || working} onclick={() => change(acts.connectCancel())}>Cancel</button>
    </div>
  {:else}
    <p><b class="sel">{box.address}</b></p>
    <p class="sub" role="status">
      {#if box.status.state === 'loading'}Getting mail, {box.status.have} {box.status.have === 1 ? 'conversation' : 'conversations'} so far.
      {:else if box.status.state === 'behind'}{box.status.reason}
      {:else}Connected.{/if}
      {#if box.checkedAt}Last checked {whenSeen(box.checkedAt)}.{/if}
    </p>
    <div class="actions">
      <button type="button" class="btn" disabled={off || working} onclick={() => change(acts.checkNow())}>Check now</button>
      <button type="button" class="btn danger" disabled={off || working} onclick={disconnect}>Disconnect</button>
    </div>
  {/if}
  {#if box && kind !== 'connecting'}
    <p class="sub">
      <a class="permission" href={PERMISSIONS} onclick={(e) => { e.preventDefault(); openLink(PERMISSIONS); }}>Remove Talaria’s permission at Google</a>.
      Other tools that use the same Google project lose access too.
    </p>
  {/if}
  {#if refused}<p class="err" role="alert">{refused}</p>{/if}
</div>
