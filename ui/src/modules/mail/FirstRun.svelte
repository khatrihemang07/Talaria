<!--
  Before sorting is on: what Talaria is doing and how far it is, what AI reads and what it never
  does, and each folder with mail as it will look there, to be put right before anything is shown
  sorted. Nothing here changes Gmail.
-->
<script lang="ts">
  import '../../lib/design/mail-folders.css';
  import { tick, untrack } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import type { AiView } from '../../lib/client/bindings';
  import { SETTING } from '../../shell/setting-names';
  import { useApp } from '../../shell/store.svelte';
  import { acts, type MailData, queries } from './adapter';
  import {
    type Folder,
    folderIcon,
    folderTree,
    guard,
    mails,
    readingModel,
    readingTime,
    send,
  } from './folder-kit.svelte';
  import MovePicker from './MovePicker.svelte';
  import Row from './Row.svelte';
  import type { MailItem, MailSorting } from './types';

  let { host }: { host: ScreenHost } = $props();

  const EXAMPLES = 3;
  let sorting = $state.raw<MailSorting | null>(null);
  let tree = $state.raw<Folder[]>([]);
  let failed = $state(false);
  let element = $state<HTMLElement>();
  const once = guard();
  const app = useApp();

  const reading = $derived(host.data<MailData>().overview?.reading.state);
  const rulesOnly = $derived(reading === 'off');
  /** Nothing goes to AI before the user says so. */
  const starting = $derived(!!sorting?.notStarted && !rulesOnly);
  let ai = $state.raw<AiView | null>(null);
  const model = $derived(ai ? readingModel(ai) : undefined);
  $effect(() => {
    if (!starting) return;
    reading;
    untrack(() => {
      void app.client
        .call('ai_view', null)
        .then((view) => (ai = view))
        .catch((error) => app.noteFailure(error));
    });
  });
  const startReading = () => once.run(() => send(host, { name: 'sorting_start', input: null }));
  const byRules = () =>
    once.run(() =>
      app.attempt(async () => {
        await app.client.call('module_setting_set', { id: 'mail', key: 'reading', value: false });
        delete app.knownSettings.mail;
        await app.refresh();
      }),
    );

  let turn = 0;
  async function read() {
    const mine = ++turn;
    try {
      const got = await queries.sorting(host.query);
      const folders = await folderTree(host, got);
      if (mine !== turn) return;
      [sorting, tree, failed] = [got, folders, false];
      await restore();
    } catch {
      if (mine === turn) failed = true;
    }
  }
  $effect(() => {
    host.data();
    untrack(() => void read());
  });
  // Reading goes on behind, so it is asked how far it is.
  $effect(() => {
    if (!checking && (!sorting?.left || rulesOnly || starting)) return;
    const timer = setInterval(() => void read(), 3000);
    return () => clearInterval(timer);
  });

  const inFolders = $derived(sorting?.folders.reduce((n, f) => n + f.count, 0) ?? 0);
  const readSoFar = $derived(inFolders + (sorting?.unsureCount ?? 0));
  const filled = $derived(sorting?.folders.filter((f) => f.count) ?? []);
  const empty = $derived(sorting?.folders.filter((f) => !f.count) ?? []);
  const checking = $derived(!!sorting && sorting.total > sorting.checked);
  const count = (n: number) => n.toLocaleString('en-US');
  const left = (minutes: number) => (minutes <= 1 ? 'a minute' : `${minutes} minutes`);
  const spent = $derived.by(() => {
    const ai = sorting?.ai;
    if (!ai?.requests) return '';
    const cost = ai.usd === null ? '' : `, about $${ai.usd < 0.01 ? '0.01' : ai.usd.toFixed(2)}`;
    return `${ai.requests === 1 ? '1 request' : `${ai.requests} requests`} to AI so far${cost}.`;
  });

  /** The row whose mail is being placed, so that focus has somewhere to go when it leaves. */
  let placing = -1;
  const buttons = () => [...(element?.querySelectorAll<HTMLElement>('.f-verb') ?? [])];
  async function restore() {
    if (placing < 0) return;
    await tick();
    if (document.activeElement !== document.body) return;
    const all = buttons();
    all[Math.min(placing, all.length - 1)]?.focus({ preventScroll: true });
    placing = -1;
  }
  function place(item: MailItem) {
    const button = element?.querySelector<HTMLElement>(`[data-f="verb-${CSS.escape(item.id)}"]`);
    placing = button ? buttons().indexOf(button) : -1;
    button?.focus();
    host.panel({ label: 'Move to', kind: 'modal', component: MovePicker, props: { ids: [item.id] } }, button);
  }
  // The inbox it becomes is read from its top, not from where this page was left.
  const turnOn = () => {
    const scroller = element?.closest('[data-scroller]');
    void once.run(async () => {
      if ((await send(host, acts.sortingOn())) && scroller) scroller.scrollTop = 0;
    });
  };
</script>

{#snippet rows(items: MailItem[], label: string)}
  <div class="mf-rows">
    {#each items as item (item.id)}
      <!-- A phone's one-line row has no room for a button: the taller form puts it under. -->
      <Row {item} {host} form={host.phone ? 'todo' : 'line'} verb={{ label, aria: `${label} ${item.headline}`, run: () => place(item) }} />
    {/each}
  </div>
{/snippet}

<div class="mf-first" class:phone={host.phone} bind:this={element}>
  <div class="mf-page">
    {#if starting}
      <header>
        <h1>Sort your mail</h1>
        <p>Talaria reads the last 30 days of your mail{sorting?.left ? `, about ${sorting.left} conversations,` : ''} to put each one in a folder. You look over the result before anything is shown sorted.</p>
      </header>
      <ul class="mf-terms">
        {#if model}
          <li>The sender, subject, date and words of each mail go to {model.name}, your AI connection, read by its model for light work{model.model ? `, ${model.model}` : ''}.</li>
        {:else if model === null}
          <li>No AI is set up for Mail yet, so there is nothing to read with.</li>
        {/if}
        <li><b>Codes and password resets never go.</b> They are recognised on your Mac.</li>
        {#if model && sorting?.left}<li>It takes {readingTime(sorting.left)}.</li>{/if}
        <li>Nothing is moved, marked or deleted in Gmail.</li>
      </ul>
      <div class="actions">
        {#if model === null}
          <button type="button" class="btn primary" onclick={() => app.openSettings('ai', SETTING.addConnection)}>Set up AI</button>
        {:else}
          <button type="button" class="btn primary" disabled={!model || host.off || once.busy} onclick={startReading}>Read my mail</button>
        {/if}
        <button type="button" class="btn" disabled={host.off || once.busy} onclick={byRules}>Sort by rules only</button>
      </div>
      <p class="sub">By rules only, fixed formats place what they can and the rest stays in your inbox. <button type="button" class="link" onclick={() => host.openSettings('reading')}>What is read, and turning it off</button></p>
    {:else}
    <header>
      <h1>Your mail, sorted</h1>
      <p>This is where your mail would go. Correct anything in the wrong place, then turn sorting on. Nothing is moved, marked or deleted in Gmail, and you can turn sorting off again.</p>
    </header>

    {#if failed && !sorting}
      <p class="err" role="alert">How far sorting is could not be read. <button type="button" class="link" onclick={read}>Try again</button></p>
    {:else if !sorting}
      <p class="sub" role="status">Reading</p>
    {:else}
      <section class="mf-progress" aria-label="Progress">
        <p role="status">
          {#if checking}
            <b>Checking {count(sorting.total)} mails with Gmail, {count(sorting.checked)} done.</b>{sorting.minutesLeft === null ? '' : ` About ${left(sorting.minutesLeft)} left.`} You can use Mail meanwhile.
          {:else if rulesOnly}
            <b>Reading with AI is off.</b> Fixed rules place what they can, and the rest stays in your inbox.
          {:else if sorting.left}
            <b>{readSoFar} read, {sorting.left} to go.</b>{sorting.minutesLeft === null ? '' : ` About ${left(sorting.minutesLeft)} left. You can use Mail meanwhile.`} Talaria reads newest first, and waits while AI is off or not set up. You can turn sorting on now; the rest is sorted as it is read.
          {:else if readSoFar}
            <b>All read.</b> {mails(inFolders)} {inFolders === 1 ? 'has' : 'have'} a folder{sorting.unsureCount ? `, ${sorting.unsureCount} ${sorting.unsureCount === 1 ? 'is' : 'are'} not sure` : ''}.
          {:else}
            <b>No mail to sort yet.</b> New mail is sorted as it arrives.
          {/if}
        </p>
        {#if sorting.left && !rulesOnly}
          <progress max={readSoFar + sorting.left} value={readSoFar} aria-label="Mail read"></progress>
        {/if}
      </section>

      {#if !rulesOnly}
      <section class="mf-ai" aria-label="What AI reads">
        <Icon name="shield" />
        <div>
          <p>Your AI connection is sent the sender, subject, date and words of a mail to place it. <b>Codes and password resets are recognised on your Mac and never sent</b>, nor is mail from senders you keep from AI.</p>
          <p class="sub">{spent} <button type="button" class="link" onclick={() => host.openSettings('reading')}>What is read, and turning it off</button></p>
        </div>
      </section>
      {/if}

      {#if sorting.unsureCount}
        <section class="mf-card mf-unsure" aria-label="Not sure">
          <div class="mf-head"><Icon name="question" /><b>Not sure</b><span class="mf-n">{mails(sorting.unsureCount)}</span></div>
          <p class="sub">Talaria could not tell where these go. They stay in your inbox until you place them.</p>
          {@render rows(sorting.unsure.slice(0, EXAMPLES), 'Place')}
          {#if sorting.unsureCount > EXAMPLES}<p class="sub">And {sorting.unsureCount - EXAMPLES} more in your inbox.</p>{/if}
        </section>
      {/if}

      {#each filled as f (f.id)}
        {@const folder = tree.find((t) => t.id === f.id)}
        <section class="mf-card" aria-label={f.name}>
          <div class="mf-head"><Icon name={folderIcon(folder?.icon ?? '')} /><b>{f.name}</b><span class="mf-n">{mails(f.count)}</span></div>
          {#if folder?.about}<p class="sub">{folder.about}</p>{/if}
          {@render rows(f.items.slice(0, EXAMPLES), 'Change')}
          {#if f.count > EXAMPLES}<p class="sub">And {f.count - EXAMPLES} more.</p>{/if}
        </section>
      {/each}
      {#if empty.length && filled.length}
        <p class="sub">Nothing yet in {empty.map((f) => f.name).join(', ')}.</p>
      {/if}
    {/if}

    <div class="mf-firstfoot">
      <button type="button" class="btn primary" disabled={!sorting || host.off || once.busy} onclick={turnOn}>Turn on sorting</button>
    </div>
    {/if}
  </div>
</div>
