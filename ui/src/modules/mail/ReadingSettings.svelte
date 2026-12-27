<!--
  Reading mail: whether mail is sorted and read by AI, what goes to the AI connection and what never
  does, the senders kept from it, and whether senders' icons are fetched.
-->
<script lang="ts">
  import '../../lib/design/mail-folders.css';
  import { onMount, tick, untrack } from 'svelte';
  import type { AiView, SettingValue } from '../../lib/client/bindings';
  import Switch from '../../lib/design/Switch.svelte';
  import Row from '../../settings/Row.svelte';
  import { useSaved } from '../../settings/saved.svelte';
  import { SETTING } from '../../shell/setting-names';
  import { screenHost } from '../../shell/screen-host';
  import { useApp } from '../../shell/store.svelte';
  import { acts, queries } from './adapter';
  import { guard, readingModel, send } from './folder-kit.svelte';
  import type { MailSorting } from './types';

  const app = useApp();
  const saved = useSaved();
  const host = screenHost(app, 'mail');
  const off = $derived(app.offline || app.locked('mail'));
  const once = guard();

  const LABELS: Record<string, string> = {
    reading: 'Read mail with AI to sort it',
    icons: "Show senders' icons",
  };
  const SORT = 'Sort mail into folders';

  let values = $state.raw<Record<string, SettingValue> | null>(
    untrack(() => app.knownSettings.mail ?? null),
  );
  let ai = $state.raw<AiView | null>(null);
  let sorting = $state.raw<MailSorting | null>(null);
  let address = $state('');
  let refused = $state('');
  let field = $state<HTMLInputElement>();
  let panel = $state<HTMLElement>();

  async function read() {
    try {
      sorting = await queries.sorting(host.query);
    } catch (error) {
      app.noteFailure(error);
    }
  }
  onMount(() => {
    void app.attempt(async () => {
      values = await app.client.call('module_settings_get', { id: 'mail' });
      app.knownSettings.mail = values;
      ai = await app.client.call('ai_view', null);
    });
  });
  $effect(() => {
    host.data();
    untrack(() => void read());
  });

  const value = (key: string) => values?.[key] !== false;
  function set(key: string, next: boolean) {
    void app.attempt(async () => {
      values = await app.client.call('module_setting_set', { id: 'mail', key, value: next });
      app.knownSettings.mail = values;
      await app.refresh();
      saved.flash(LABELS[key]!);
    });
  }

  /** The connection Mail reads with: undefined until asked, null when there is none. */
  const connection = $derived(ai ? readingModel(ai) : undefined);

  const readAll = () =>
    host.confirm(
      'Read everything again?',
      'AI reads your mail once more, which uses AI again. Your notes and the places you chose are kept.',
      'Read again',
      () => void send(host, acts.sortingAgain()),
    );

  async function turn(on: boolean) {
    await once.run(async () => {
      await send(host, on ? acts.sortingOn() : { name: 'sorting_off', input: null });
      await read();
    });
    await tick();
    if (document.activeElement === document.body)
      panel?.querySelector<HTMLElement>(`[aria-label="${SORT}"]`)?.focus({ preventScroll: true });
  }

  function keep(of: string, on: boolean) {
    void once.run(async () => {
      if (!(await send(host, acts.keepFromAi(of, on)))) return;
      if (on) address = '';
      await read();
      await tick();
      field?.focus({ preventScroll: true });
    });
  }
  function add(event: SubmitEvent) {
    event.preventDefault();
    const of = address.trim();
    refused = /^[^\s@]+@[^\s@]+$/.test(of) ? '' : 'Enter a full email address.';
    if (refused) return field?.focus();
    keep(of, true);
  }
</script>

<div class="group" bind:this={panel}>
  <Row name={SORT} help="Turned off, your inbox is a plain list again. Nothing is lost: folders, notes and summaries are kept, and come back when you turn it on.">
    {#snippet control()}
      <Switch label={SORT} checked={sorting?.on === true} disabled={off || !sorting || once.busy} onchange={(on) => turn(on)} />
    {/snippet}
  </Row>
  <Row name={LABELS.reading!} help="The sender, subject, date and words of a mail go to your AI connection, without web addresses, to place it and sum it up.">
    {#snippet control()}
      <Switch label={LABELS.reading!} checked={!!values && value('reading')} disabled={off || !values} onchange={(on) => set('reading', on)} />
    {/snippet}
  </Row>
  <p class="sub"><b>Codes and password resets never do.</b> They are recognised on your Mac.</p>
  {#if connection === null}
    <p class="sub">No AI is set up for Mail, so nothing is read and mail is placed only by fixed rules.</p>
    <div class="need"><button type="button" class="btn" onclick={() => app.openSettings('ai', SETTING.addConnection)}>Set up AI</button></div>
  {:else if connection}
    <p class="sub">Read by {connection.name}, with its model for light work{connection.model ? `, ${connection.model}` : ''}.</p>
    <div class="actions">
      <button type="button" class="btn" disabled={off || !values || !value('reading')} onclick={(e) => { e.currentTarget.focus(); readAll(); }}>Read everything again</button>
    </div>
  {/if}
</div>

<div class="group">
  <h3>Senders never sent to AI</h3>
  {#if sorting?.kept.length}
    <ul class="mf-kept">
      {#each sorting.kept as of (of)}
        <li class="set">
          <span class="l sel">{of}</span>
          <button type="button" class="btn mf-small" aria-label="Remove {of}" disabled={off || once.busy} onclick={() => keep(of, false)}>Remove</button>
        </li>
      {/each}
    </ul>
  {:else if sorting}
    <p class="sub">None. Add an address and its mail is placed without AI.</p>
  {/if}
  <form class="mf-newname" onsubmit={add} novalidate>
    <input class="field" type="email" aria-label="Sender's address" placeholder="Sender's address" autocomplete="off" autocapitalize="off" spellcheck="false" enterkeyhint="done" aria-invalid={refused ? true : undefined} bind:value={address} bind:this={field} oninput={() => (refused = '')} />
    <button type="submit" class="btn" disabled={off || once.busy || !address.trim()}>Add</button>
  </form>
  {#if refused}<p class="err" role="alert">{refused}</p>{/if}
</div>

<div class="group">
  <Row name={LABELS.icons!} help="Each sender's icon is asked of that company's own website, once. None is asked for free mail services.">
    {#snippet control()}
      <Switch label={LABELS.icons!} checked={!!values && value('icons')} disabled={off || !values} onchange={(on) => set('icons', on)} />
    {/snippet}
  </Row>
</div>
