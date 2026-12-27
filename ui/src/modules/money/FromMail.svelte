<!--
  Statements from Mail: the switch, how the looking and fetching stands, and the senders found.
  While it is off there is only the switch.
-->
<script lang="ts">
  import Switch from '../../lib/design/Switch.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import { SETTING } from '../../shell/setting-names';
  import { useApp } from '../../shell/store.svelte';
  import { MAIL_SETTING, openMail, unavailable } from './mail-link';
  import { fetching, lastLooked } from './mail-words';
  import { reading } from './reading.svelte';
  import Sender from './Sender.svelte';
  import type { MoneyMail } from './types';

  let { host }: { host: ScreenHost } = $props();
  const app = useApp();
  const asked = reading<MoneyMail>(
    () => 'mail',
    () => app.data.money,
    () => host.query('mail', null),
  );
  const mail = $derived(asked.value);
  const why = $derived(unavailable(app));
  const senders = $derived(mail?.senders.filter((s) => s.state !== 'off') ?? []);
  const off = $derived(mail?.senders.filter((s) => s.state === 'off') ?? []);
  const approved = $derived(senders.some((s) => s.state === 'on'));

  // Looking and fetching move on by themselves.
  const busy = $derived(!!mail?.busy);
  $effect(() => {
    if (!busy || host.off) return;
    const timer = setInterval(() => void app.refresh(), 2000);
    return () => clearInterval(timer);
  });

  const allow = (value: boolean) =>
    app.attempt(async () => {
      await app.client.call('module_setting_set', { id: 'money', key: MAIL_SETTING, value });
      await app.refresh();
    });
</script>

{#if !mail}
  <p class="sub" role="status">{app.offline ? 'Shown when your Mac answers.' : 'Reading'}</p>
{:else}
  <div class="group" data-set={SETTING.moneyFromMail}>
    <div class="set">
      <div class="l">
        <b>{SETTING.moneyFromMail}</b>
        <small>Mail hands over the files of statement mails from senders you approve, and nothing else of them.</small>
        {#if why}<small class="tx-warn">{why}</small>{/if}
      </div>
      <Switch label={SETTING.moneyFromMail} checked={mail.allowed} disabled={host.off || (!!why && !mail.allowed)} onchange={allow} />
    </div>
    {#if why}<button type="button" class="btn tx-mend" onclick={() => openMail(app)}>Open Mail’s settings</button>{/if}
  </div>

  {#if mail.allowed}
    <div class="group tx-mailstate">
      <p role="status">
        {#if mail.busy}<span class="spin" aria-hidden="true"></span>{/if}
        {mail.busy === 'finding' ? 'Looking for senders' : mail.busy === 'fetching' ? fetching(mail) : lastLooked(mail, host.now.date)}
      </p>
      {#if mail.trouble && !why}
        <p class="tx-warn" role="alert">{mail.trouble}</p>
        <button type="button" class="btn" onclick={() => openMail(app)}>Open Mail’s settings</button>
      {/if}
      <div class="actions">
        <button type="button" class="btn" disabled={host.off || !!mail.busy} onclick={() => host.act('mail_find', null)}>Look again</button>
        {#if approved}
          <button type="button" class="btn" disabled={host.off || !!mail.busy} onclick={() => host.act('mail_check', null)}>Check now</button>
        {/if}
      </div>
    </div>
    {#if senders.length || off.length}
      <div class="group tx-sets">
        <h3>Senders</h3>
        {#each senders as sender (sender.address)}
          <Sender {sender} {host} />
        {/each}
        {#if off.length}
          <details class="tx-off">
            <summary>Turned off ({off.length})</summary>
            {#each off as sender (sender.address)}
              <Sender {sender} {host} />
            {/each}
          </details>
        {/if}
      </div>
    {:else if !mail.busy && mail.checked}
      <p class="sub">No mails with statements were found.</p>
    {/if}
  {/if}
{/if}
