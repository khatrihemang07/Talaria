<!--
  Statements from Mail: the switch, how the checking stands, those approved, those to decide, and
  the search for more. While it is off there is only the switch.
-->
<script lang="ts">
  import { tick, untrack } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import Switch from '../../lib/design/Switch.svelte';
  import Row from '../../settings/Row.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import { SETTING } from '../../shell/setting-names';
  import type { MoneyData } from './adapter';
  import { useApp } from '../../shell/store.svelte';
  import { MAIL_SETTING, openMail, unavailable } from './mail-link';
  import { began, duration, elapsed, idleSaid, linksOnly, runSaid, searchedSaid, whenSaid, type Began } from './mail-words';
  import { whileBusy } from './polling.svelte';
  import { reading } from './reading.svelte';
  import { see } from './seen.svelte';
  import Sender from './Sender.svelte';
  import SenderWindow from './SenderWindow.svelte';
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
  const senders = $derived(mail?.senders ?? []);
  const approved = $derived(senders.filter((s) => s.state === 'on'));
  const waiting = $derived(senders.filter((s) => s.state === 'new' && !linksOnly(s)));
  const off = $derived(senders.filter((s) => s.state === 'off'));
  const links = $derived(senders.filter(linksOnly));
  /** No sender is known, though mail has been looked through. */
  const none = $derived(!senders.length && !mail?.search && !!(mail?.searched || mail?.checked));
  // A check and a search for senders go on apart, and may both be under way.
  /** Under way as far as this device can know: nothing is heard while changes are off. */
  const checking = $derived(!!mail?.checking && !host.off);
  const searching = $derived(!!mail?.search && !host.off);
  const running = $derived(checking || searching);
  // Looking, fetching and searching move on by themselves.
  whileBusy(app, () => running);
  const answered = $derived(mail ? Date.now() : 0);
  /** When the check was first seen here, for where the engine says nothing of its time. */
  let seen = $state(Date.now());
  let now = $state(Date.now());
  $effect(() => {
    if (checking) seen = Date.now();
  });
  $effect(() => {
    if (!running) return;
    now = Date.now();
    const timer = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(timer);
  });
  let check = $state.raw<Began | null>(null);
  let searchBegan = $state.raw<Began | null>(null);
  $effect.pre(() => {
    const run = mail?.run;
    check = run ? began(untrack(() => check), run, answered) : null;
  });
  $effect.pre(() => {
    const run = mail?.search;
    searchBegan = run ? began(untrack(() => searchBegan), run, answered) : null;
  });
  const checkedFor = $derived(duration(elapsed(check?.at ?? seen, now)));
  const searchedFor = $derived(duration(elapsed(searchBegan?.at ?? answered, now)));
  /** When Search was pressed: the progress it sets off is then brought into view. */
  let pressed = 0;
  /** The search under way is the one pressed for here. */
  let mine = false;
  let found = $state<HTMLElement>();
  $effect(() => {
    // Both are read first: a run that reads neither would never be run again.
    const line = searching ? found : undefined;
    if (!pressed || !line) return;
    // Not for a later search, where the one pressed for ended before it was seen.
    const late = Date.now() - pressed > 5000;
    pressed = 0;
    if (late) return;
    mine = true;
    line.scrollIntoView?.({ block: 'nearest' });
  });
  // Senders just found make the page longer above it. Still looked at, it is kept in view.
  function visible(line: HTMLElement) {
    const { top, bottom } = line.getBoundingClientRect();
    // What the margin keeps clear of holds the phone's own bar.
    const clear = Number.parseFloat(getComputedStyle(line).scrollMarginBottom) || 0;
    return top >= 0 && bottom <= window.innerHeight - Math.max(0, clear - 16);
  }
  let inView = false;
  let searched = false;
  $effect.pre(() => {
    if (!mail) return;
    const line = untrack(() => found);
    inView = !!line && visible(line);
  });
  $effect(() => {
    // At each answer, not only at the end: a short search may follow the one pressed for.
    if (!mail) return;
    const keep = mine && inView;
    if (searched && !searching) mine = false;
    searched = searching;
    const line = untrack(() => found);
    if (keep && line && !visible(line)) line.scrollIntoView?.({ block: 'nearest' });
  });
  async function search() {
    if (mail?.search) return;
    pressed = Date.now();
    if (!(await host.act('mail_find', null))) pressed = 0;
  }
  /** What the engine says the switch does. */
  const help = $derived(app.info('money')?.settings.find((d) => d.key === MAIL_SETTING)?.help);
  // Seeing the senders here counts as being told of them.
  $effect(() => {
    if (!mail) return;
    const count = waiting.length;
    untrack(() => see(count));
  });

  const rowOf = (address: string) =>
    [...document.querySelectorAll<HTMLElement>('.tx-sender')].find(
      (row) => row.dataset.address === address,
    );

  /** A sender just decided, whose row moves to another group once the answer is here. */
  let wanted: { address: string; on: boolean; keyboard: boolean } | null = null;
  /** The sender its window showed last. */
  let viewed: string | null = null;

  async function deciding(
    address: string,
    on: boolean,
    keyboard: boolean,
    send: () => Promise<boolean>,
  ) {
    viewed = null;
    const mine = { address, on, keyboard };
    wanted = mine;
    if (!(await send()) && wanted === mine) wanted = null;
  }

  /** The keyboard goes with the row, unless it has since gone elsewhere. */
  function follow({ address, keyboard }: { address: string; keyboard: boolean }) {
    const at = document.activeElement;
    if (at && at !== document.body && !at.matches('.dialog, .tx-sender *')) return;
    const row = rowOf(address);
    const fold = row?.closest('details');
    if (fold && !fold.open) {
      // A press of the mouse unfolds nothing.
      if (!keyboard) return fold.querySelector('summary')?.focus({ preventScroll: true });
      fold.open = true;
    }
    row?.querySelector<HTMLElement>('[role="switch"]')?.focus({ preventScroll: !keyboard });
  }
  $effect(() => {
    const now = senders;
    const moved = wanted;
    if (!moved) return;
    const sender = now.find((s) => s.address === moved.address);
    if (!sender || (sender.state === 'on') !== moved.on) return;
    wanted = null;
    follow(moved);
  });

  // Closed after stepping, the window leaves the keyboard on the row of the sender it showed.
  const windowed = $derived(
    app.layers.some((l) => l.kind === 'panel' && l.spec.component === SenderWindow),
  );
  $effect(() => {
    if (windowed || !viewed) return;
    const row = rowOf(viewed);
    viewed = null;
    // After the dialog has given it back to what opened it.
    void tick().then(() => row?.querySelector<HTMLElement>('.tx-open')?.focus());
  });
  const shown = (address: string) => {
    viewed = address;
  };

  const allow = (value: boolean) =>
    app.attempt(async () => {
      await app.client.call('module_setting_set', { id: 'money', key: MAIL_SETTING, value });
      await app.refresh();
    });
</script>

{#snippet rows(list: MoneySender[])}
  {@const group = list.map((s) => s.address)}
  {#each list as sender (sender.address)}
    <Sender {sender} {group} {host} {deciding} {shown} />
  {/each}
{/snippet}

{#snippet folded(title: string, list: MoneySender[])}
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
      {#if checking}
        <p role="status"><span class="spin" aria-hidden="true"></span>{runSaid(mail)}</p>
        <!-- Outside the status, so that it is not read out each second. -->
        <p class="sub tx-time">{checkedFor} so far</p>
      {:else if none}
        <p role="status">No mails with statements were found.</p>
        <p class="sub">{#if mail.searched}Last searched {whenSaid(mail.searched.at, host.now.date)}{mail.searched.late ? ', and ran out of time' : ''}. {/if}A sender shows here once it mails a statement.</p>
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
      <!-- While Mail cannot give, nothing can be checked or searched for. -->
      {#if approved.length && !why}
        <!-- Under way it only says it is off: a button that is off drops the keyboard. -->
        <button type="button" class="btn primary" disabled={host.off} aria-disabled={mail.checking || undefined} onclick={() => mail.checking || host.act('mail_check', null)}>Check now</button>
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
        <button type="button" class="btn" aria-label="Find new senders" disabled={host.off || !!why} aria-disabled={!!mail.search || undefined} onclick={search}>Search</button>
      </div>
      <!-- A search is said under the button that asks for it, so that it is seen from there.
           Where no sender is known, how the last one ended is already said at the top. -->
      {#if searching || (mail.searched && !none)}
        <div class="tx-searched" bind:this={found}>
          <!-- One status for both, so that how a search ended is read out. -->
          <p class={searching ? undefined : 'sub tx-time'} role="status">
            {#if searching}<span class="spin" aria-hidden="true"></span>Searching your mail for new senders{:else}{searchedSaid(mail.searched!, host.now.date)}{/if}
          </p>
          {#if searching}<p class="sub tx-time">{searchedFor} so far</p>{/if}
        </div>
      {/if}
    </div>
  {/if}
{/if}
