<!--
  A folder's sentence was changed: the mail that would move to it by the new one, each with a tick.
  Nothing moves by itself, and only the ticked ones do.
-->
<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import { acts, queries } from './adapter';
  import { type Folder, guard, mails, send } from './folder-kit.svelte';
  import Ticks from './Ticks.svelte';
  import type { MailItem } from './types';

  let { host, folder, about, done }: { host: ScreenHost; folder: Folder; about: string; done: () => void } = $props();

  let found = $state.raw<MailItem[] | null>(null);
  let left = $state<Record<string, boolean>>({});
  const sections = $derived(folder.sections.filter((s) => s.id !== 'accounts/codes'));
  let picked = $state('');
  /** Mail lies in a section where there are any. */
  const into = $derived(picked || (sections[0]?.id ?? folder.id));
  const chosen = $derived((found ?? []).filter((m) => !left[m.id]).map((m) => m.id));
  const once = guard();

  let timer: ReturnType<typeof setTimeout> | undefined;
  let gone = false;
  async function look() {
    try {
      const got = await queries.folderPreview(host.query, { id: folder.id, about });
      if (gone) return;
      if (got.ready) found = got.items;
      else timer = setTimeout(() => void look(), 1000);
    } catch {
      found = [];
    }
  }
  onMount(() => void look());
  onDestroy(() => {
    gone = true;
    clearTimeout(timer);
  });

  const move = () =>
    once.run(async () => {
      if (await send(host, acts.move(chosen, into, true))) done();
    });
</script>

<div class="mf-offer">
  {#if !found}
    <p class="sub" role="status">Looking for mail that would move</p>
  {:else if found.length}
    <Ticks items={found} bind:left />
    {#if sections.length}
      <label><span class="label">Into</span><select class="field" value={into} onchange={(e) => (picked = e.currentTarget.value)}>
        {#each sections as s (s.id)}<option value={s.id}>{s.name}</option>{/each}
      </select></label>
    {/if}
    <div class="actions">
      <button type="button" class="btn primary" disabled={host.off || once.busy || !chosen.length} onclick={move}>Move {mails(chosen.length)}</button>
      <button type="button" class="btn plain" onclick={done}>Leave them</button>
    </div>
  {:else}
    <p class="sub" role="status">No other mail to move. New mail is sorted by the new sentence. <button type="button" class="link" onclick={done}>Close</button></p>
  {/if}
</div>
