<!--
  Statements from Mail: the switch, how the looking and fetching stands, and the senders found.
  While it is off there is only the switch.
-->
<script lang="ts">
  import { untrack } from 'svelte';
  import Switch from '../../lib/design/Switch.svelte';
  import Row from '../../settings/Row.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import { SETTING } from '../../shell/setting-names';
  import type { MoneyData } from './adapter';
  import { useApp } from '../../shell/store.svelte';
  import { MAIL_SETTING, openMail, unavailable } from './mail-link';
  import { fetching, lastLooked } from './mail-words';
  import { whileBusy } from './polling.svelte';
  import { reading } from './reading.svelte';
  import { see } from './seen.svelte';
  import Sender from './Sender.svelte';
  import type { MoneyMail, MoneySender } from './types';

  let { host }: { host: ScreenHost } = $props();
  const app = useApp();
  const asked = reading<MoneyMail>(
    () => 'mail',
    () => app.data.money,
    () => host.query('mail', null),
  );
  const mail = $derived(asked.value);
  const why = $derived(unavailable(app));
  /** Files that came and still wait: for a password, an account, or figures to be looked at. */
  const held = $derived(host.data<MoneyData>().overview?.stops.length ?? 0);
  /** Never sent a file: there is nothing to fetch, so nothing to decide. */
  const linksOnly = (s: MoneySender) => s.state === 'new' && s.withoutFile >= s.mails;
  const senders = $derived(mail?.senders.filter((s) => s.state !== 'off' && !linksOnly(s)) ?? []);
  const links = $derived(mail?.senders.filter(linksOnly) ?? []);
  const off = $derived(mail?.senders.filter((s) => s.state === 'off') ?? []);
  const approved = $derived(senders.some((s) => s.state === 'on'));

  // Looking and fetching move on by themselves.
  whileBusy(app, () => !!mail?.busy && !host.off);
  /** What the engine says the switch does. */
  const help = $derived(app.info('money')?.settings.find((d) => d.key === MAIL_SETTING)?.help);
  // Seeing the senders here counts as being told of them.
  $effect(() => {
    if (!mail) return;
    const waiting = mail.senders.filter((s) => s.state === 'new' && !linksOnly(s)).length;
    untrack(() => see(waiting));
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
  <div class="group">
    <Row name={SETTING.moneyFromMail} help={[help, why].filter(Boolean).join(' ')} quiet>
      {#snippet control()}
        <Switch label={SETTING.moneyFromMail} checked={mail.allowed} disabled={host.off || (!!why && !mail.allowed)} onchange={allow} />
      {/snippet}
    </Row>
    {#if why}<button type="button" class="btn tx-mend" onclick={() => openMail(app)}>Open Mail’s settings</button>{/if}
  </div>

  {#if mail.allowed}
    <div class="group tx-mailstate">
      <p role="status">
        {#if mail.busy}<span class="spin" aria-hidden="true"></span>{/if}
        {mail.busy === 'finding' ? 'Looking for senders' : mail.busy === 'fetching' ? fetching(mail) : lastLooked(mail, host.now.date)}
      </p>
      {#if held}
        <p class="tx-warn">{held === 1 ? '1 statement waits' : `${held} statements wait`} for you on Transactions.</p>
      {/if}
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
    {#if senders.length || off.length || links.length}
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
        {#if links.length}
          <details class="tx-off">
            <summary>Only links, no files ({links.length})</summary>
            {#each links as sender (sender.address)}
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
