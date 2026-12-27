<!--
  A new folder. What would move into it is shown first, each mail with a tick. Without AI there is
  nothing to show, and new mail is sorted by the sentence.
-->
<script lang="ts">
  import { onDestroy, onMount, untrack } from 'svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import { acts, queries } from './adapter';
  import { guard, mails, send } from './folder-kit.svelte';
  import type { MailItem } from './types';

  let { host, done }: { host: ScreenHost; done: (made: boolean) => void } = $props();

  let name = $state('');
  let about = $state('');
  let invalid = $state(false);
  let field = $state<HTMLInputElement>();
  /** What would move, and for which words. */
  let found = $state.raw<{ key: string; items: MailItem[] } | null>(null);
  let looking = $state(false);
  let left = $state<Record<string, boolean>>({});
  const once = guard();

  const key = $derived(JSON.stringify([name.trim(), about.trim()]));
  const current = $derived(found?.key === key ? found.items : []);
  const chosen = $derived(current.filter((m) => !left[m.id]));

  // Each asking goes to AI, so it waits for the typing to stop.
  const PAUSE = 900;
  let timer: ReturnType<typeof setTimeout> | undefined;
  async function look(asked: string) {
    const [name, about] = JSON.parse(asked) as [string, string];
    try {
      const got = await queries.folderPreview(host.query, { name, about });
      if (asked !== key) return;
      if (!got.ready) {
        timer = setTimeout(() => void look(asked), 1000);
        return;
      }
      found = { key: asked, items: got.items };
    } catch {
      found = { key: asked, items: [] };
    }
    looking = false;
  }
  $effect(() => {
    const asked = key;
    untrack(() => {
      clearTimeout(timer);
      looking = !!name.trim() && found?.key !== asked;
      if (looking) timer = setTimeout(() => void look(asked), PAUSE);
    });
  });
  onDestroy(() => clearTimeout(timer));
  onMount(() => field?.focus());

  function create(event: SubmitEvent) {
    event.preventDefault();
    if (!name.trim()) {
      invalid = true;
      return field?.focus();
    }
    const ids = chosen.map((m) => m.id);
    void once.run(async () => {
      const input = { name: name.trim(), about: about.trim(), ...(ids.length ? { ids } : {}) };
      if (await send(host, acts.folderSave(input))) done(true);
    });
  }
</script>

<form class="mf-new" onsubmit={create}>
  <h3>A new folder</h3>
  <label><span class="label">Name</span><input class="field" maxlength="40" autocomplete="off" enterkeyhint="next" placeholder="Trips" aria-invalid={invalid && !name.trim() ? true : undefined} bind:value={name} bind:this={field} /></label>
  {#if invalid && !name.trim()}<p class="err" role="alert">Give it a name.</p>{/if}
  <label><span class="label">What goes in it</span><input class="field" maxlength="200" autocomplete="off" enterkeyhint="done" placeholder="Flights to Goa and hotel stays" bind:value={about} /></label>
  {#if current.length}
    <div class="mf-preview">
      <b role="status">{mails(chosen.length)} would move</b>
      <ul>
        {#each current as m (m.id)}
          <li>
            <label>
              <input type="checkbox" checked={!left[m.id]} onchange={(e) => (left = { ...left, [m.id]: !e.currentTarget.checked })} />
              <span><b>{m.who}</b><small>{m.headline}</small></span>
            </label>
          </li>
        {/each}
      </ul>
    </div>
  {:else}
    <p class="sub" role="status">
      {#if looking}Looking for mail that would move
      {:else if name.trim()}No mail to move now. New mail will be sorted by this sentence.
      {:else}The mails that would move appear here before anything does.{/if}
    </p>
  {/if}
  <div class="actions">
    <button type="submit" class="btn primary" disabled={host.off || once.busy}>Create folder</button>
    <button type="button" class="btn plain" onclick={() => done(false)}>Cancel</button>
  </div>
</form>
