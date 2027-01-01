<!--
  Statements from Mail: the switch, how the checking stands, those approved, those to decide, and
  the search for more. While it is off there is only the switch.
-->
<script lang="ts">
  import { untrack } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import Switch from '../../lib/design/Switch.svelte';
  import Row from '../../settings/Row.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import { SETTING } from '../../shell/setting-names';
  import type { MoneyData } from './adapter';
  import { useApp } from '../../shell/store.svelte';
  import { MAIL_SETTING, openMail, unavailable } from './mail-link';
  import { duration, idleSaid, linksOnly, type Mail, runSaid, type Sender as From, startOf, whenSaid } from './mail-words';
  import { whileBusy } from './polling.svelte';
  import { reading } from './reading.svelte';
  import { see } from './seen.svelte';
  import Sender from './Sender.svelte';

  let { host }: { host: ScreenHost } = $props();
  const app = useApp();
  const asked = reading<Mail>(
    () => 'mail',
    () => app.data.money,
    () => host.query('mail', null),
  );
  const mail = $derived(asked.value);
  const why = $derived(unavailable(app));
  /** Files that came and still wait: for a password, an account, or figures to be looked at. */
  const held = $derived(host.data<MoneyData>().overview?.stops.length ?? 0);
  const senders = $derived(mail?.senders ?? []);
  const approved = $derived(senders.filter((s) => s.state === 'on'));
  const waiting = $derived(senders.filter((s) => s.state === 'new' && !linksOnly(s)));
  const off = $derived(senders.filter((s) => s.state === 'off'));
  const links = $derived(senders.filter(linksOnly));
  const none = $derived(!senders.length && !mail?.busy && !!mail?.checked);
  /** A search for new senders alone holds up no check. */
  const checking = $derived(mail?.busy === 'finding' || mail?.busy === 'fetching');

  // Looking and fetching move on by themselves.
  whileBusy(app, () => !!mail?.busy && !host.off);
  /** When this run was first seen; time is counted up from then. */
  const run = $derived(mail?.busy ? `${mail.checked} ${mail.run?.started ?? mail.busy}` : null);
  const since = $derived(startOf(run, Date.now()));
  let now = $state(Date.now());
  $effect(() => {
    if (!run) return;
    now = Date.now();
    const timer = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(timer);
  });
  const elapsed = $derived(duration(Math.max(0, Math.floor((now - since) / 1000))));
  /** What the engine says the switch does. */
  const help = $derived(app.info('money')?.settings.find((d) => d.key === MAIL_SETTING)?.help);
  // Seeing the senders here counts as being told of them.
  $effect(() => {
    if (!mail) return;
    const count = waiting.length;
    untrack(() => see(count));
  });

  const allow = (value: boolean) =>
    app.attempt(async () => {
      await app.client.call('module_setting_set', { id: 'money', key: MAIL_SETTING, value });
      await app.refresh();
    });
</script>

{#snippet rows(list: From[])}
  {@const group = list.map((s) => s.address)}
  {#each list as sender (sender.address)}
    <Sender {sender} {group} {host} />
  {/each}
{/snippet}

{#snippet folded(title: string, list: From[])}
  {#if list.length}
    <details class="tx-off">
      <summary><Icon name="chevron" />{title} ({list.length})</summary>
      {@render rows(list)}
    </details>
  {/if}
{/snippet}

{#snippet folds()}
  {@render folded('Turned off', off)}
  {@render folded('Only links, no files', links)}
{/snippet}

{#if !mail}
  <p class="sub" role="status">{app.away ? 'Shown when your Mac answers.' : 'Reading'}</p>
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
      {#if mail.busy}
        <p role="status"><span class="spin" aria-hidden="true"></span>{runSaid(mail)}</p>
        <!-- Outside the status, so that it is not read out each second. -->
        <p class="sub tx-time">{elapsed} so far</p>
      {:else if none}
        <p role="status">No mails with statements were found.</p>
        <p class="sub">Last searched {whenSaid(mail.checked!, host.now.date)}. A sender shows here once it mails a statement.</p>
      {:else}
        <p class="tx-time" role="status">{idleSaid(mail, host.now.date)}</p>
      {/if}
      {#if held}
        <p class="tx-warn">{held === 1 ? '1 statement waits' : `${held} statements wait`} for you on Transactions.</p>
      {/if}
      {#if mail.trouble && !why}
        <p class="tx-warn" role="alert">{mail.trouble}</p>
        <button type="button" class="btn" onclick={() => openMail(app)}>Open Mail’s settings</button>
      {/if}
      {#if approved.length}
        <button type="button" class="btn primary" disabled={host.off || checking} onclick={() => host.act('mail_check', null)}>Check now</button>
        <p class="sub">Checks your approved senders for new statements. The more that is new, the longer it takes.</p>
      {/if}
    </div>

    {#if approved.length}
      <div class="group tx-sets">
        <h3>Approved senders ({approved.length})</h3>
        <div class="tx-rows">{@render rows(approved)}</div>
      </div>
    {/if}
    {#if waiting.length}
      <div class="group tx-sets">
        <h3>To decide ({waiting.length})</h3>
        <div class="tx-rows">{@render rows(waiting)}</div>
        {#if off.length || links.length}<div class="tx-rows tx-folds">{@render folds()}</div>{/if}
      </div>
    {:else if off.length || links.length}
      <div class="group tx-sets">
        <div class="tx-rows">{@render folds()}</div>
      </div>
    {/if}

    <div class="group">
      <div class="set tx-find">
        <div class="l">
          <b>Find new senders</b>
          <small>Searches all your mail. Takes a few minutes. Fetches no statements.</small>
        </div>
        <button type="button" class="btn" aria-label="Find new senders" disabled={host.off || !!mail.busy} onclick={() => host.act('mail_find', null)}>Search</button>
      </div>
    </div>
  {/if}
{/if}
