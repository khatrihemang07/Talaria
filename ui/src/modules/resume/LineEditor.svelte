<!-- One line of a page: its words, taking it out, or putting one that did not fit in its place. -->
<script lang="ts">
  import { onMount } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import type { BodyHost } from '../../lib/modules/types';
  import { useApp } from '../../shell/store.svelte';
  import { grow } from '../../shell/grow';
  import { acts } from './adapter';
  import { changer } from './change.svelte';
  import Rich from './Rich.svelte';
  import type { ResumeLine, ResumePage } from './types';

  let { page, line, host, close }: { page: ResumePage; line: ResumeLine; host: BodyHost; close: () => void } =
    $props();
  const change = changer(useApp());

  const key = $derived(`resume:line:${page.id}:${line.id}`);
  const text = $derived(host.draft(key) ?? line.text);
  /** Those written for the same entry come first: they are the likelier swap. */
  const spare = $derived(
    [...page.spare].sort((a, b) => Number(b.under === line.under) - Number(a.under === line.under)),
  );
  let choosing = $state(false);

  let box = $state<HTMLTextAreaElement>();
  let root = $state<HTMLElement>();
  onMount(() => {
    box?.focus({ preventScroll: true });
    root?.scrollIntoView({ block: 'nearest' });
  });

  function cancel() {
    host.setDraft(key, undefined);
    close();
  }
  async function done(act: { name: string; input: unknown }) {
    if (!(await change.run(act))) return;
    host.setDraft(key, undefined);
    close();
  }
  async function save(event?: SubmitEvent) {
    event?.preventDefault();
    if (!text.trim()) return;
    if (text.trim() === line.text) return cancel();
    await done(acts.lineSave(page.id, line.id, text.trim()));
  }
  function keys(event: KeyboardEvent) {
    // A line is one paragraph, so Return saves.
    if (event.key === 'Enter' && event.target === box) {
      event.preventDefault();
      void save();
    } else if (event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      cancel();
    }
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<form class="r-editor" aria-label="Edit line" bind:this={root} onsubmit={save} onkeydown={keys}>
  <textarea class="field" rows="2" aria-label="Line under {line.under}" bind:this={box} value={text} use:grow={text} oninput={(e) => host.setDraft(key, e.currentTarget.value)}></textarea>
  {#if change.refused}<p class="err" role="alert">{change.refused}</p>{/if}
  <div class="actions">
    <button type="submit" class="btn primary" disabled={change.off || !text.trim()}>Save</button>
    <button type="button" class="btn" onclick={cancel}>Cancel</button>
    <span class="grow"></span>
    {#if spare.length}
      <button type="button" class="btn plain" aria-expanded={choosing} onclick={() => (choosing = !choosing)}>Use another</button>
    {/if}
    <button type="button" class="btn plain r-danger" disabled={change.off} onclick={() => done(acts.lineRemove(page.id, line.id))}>Take out</button>
  </div>
  {#if choosing}
    <ul class="r-spares" aria-label="Lines that did not fit">
      {#each spare as other (other.id)}
        <li>
          <button type="button" disabled={change.off} onclick={() => done(acts.lineUse(page.id, other.id, line.id))}>
            <span><Rich text={other.text} /><small>{other.under}</small></span>
            <Icon name="chevron" />
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</form>
