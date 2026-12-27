<!--
  A new folder. What would move into it is shown first, each mail with a tick. Without AI there is
  nothing to show, and new mail is sorted by the sentence.
-->
<script lang="ts">
  import { onDestroy, onMount, untrack } from 'svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import { acts, queries } from './adapter';
  import { guard, send } from './folder-kit.svelte';
  import Ticks from './Ticks.svelte';
  import type { MailItem } from './types';

  let { host, done }: { host: ScreenHost; done: (made: boolean) => void } = $props();

  let name = $state('');
  let about = $state('');
  let invalid = $state(false);
  let field = $state<HTMLInputElement>();
  /** What would move, and for which words. */
  let found = $state.raw<{ key: string; items: MailItem[]; noAi?: boolean } | null>(null);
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
      found = { key: asked, items: got.items, noAi: got.noAi };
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
  let form = $state<HTMLFormElement>();
  /** A keyboard coming up shrinks the screen: what is typed stays above the button. */
  function reveal() {
    const at = document.activeElement;
    // After the sheet has taken its new height.
    if (at instanceof HTMLInputElement && form?.contains(at))
      requestAnimationFrame(() => at.scrollIntoView({ block: 'nearest' }));
  }
  onMount(() => {
    field?.focus();
    const views: EventTarget[] = [window, ...(window.visualViewport ? [window.visualViewport] : [])];
    for (const view of views) view.addEventListener('resize', reveal);
    return () => {
      for (const view of views) view.removeEventListener('resize', reveal);
    };
  });

  let sentence = $state<HTMLInputElement>();
  // The phone keyboard's Next only sends Enter, which would make the folder before its sentence.
  function next(event: KeyboardEvent) {
    if (event.key !== 'Enter' || event.isComposing || !host.phone) return;
    event.preventDefault();
    sentence?.focus();
  }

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

<form class="mf-new" bind:this={form} onfocusin={reveal} onsubmit={create}>
  <h3>A new folder</h3>
  <label><span class="label">Name</span><input class="field" maxlength="40" autocomplete="off" enterkeyhint="next" placeholder="Trips" aria-invalid={invalid && !name.trim() ? true : undefined} bind:value={name} bind:this={field} onkeydown={next} /></label>
  {#if invalid && !name.trim()}<p class="err" role="alert">Give it a name.</p>{/if}
  <label><span class="label">What goes in it</span><input class="field" maxlength="200" autocomplete="off" enterkeyhint="done" placeholder="Flights to Goa and hotel stays" bind:value={about} bind:this={sentence} /></label>
  {#if current.length}
    <Ticks items={current} bind:left />
  {:else}
    <p class="sub" role="status">
      {#if looking}Looking for mail that would move
      {:else if name.trim() && found?.noAi}AI is off, so nothing is sorted by this sentence. Move mail in yourself.
      {:else if name.trim()}No mail to move now. New mail will be sorted by this sentence.
      {:else}The mails that would move appear here before anything does.{/if}
    </p>
  {/if}
  <div class="actions">
    <button type="submit" class="btn primary" disabled={host.off || once.busy}>Create folder</button>
    <button type="button" class="btn plain" onclick={() => done(false)}>Cancel</button>
  </div>
</form>
