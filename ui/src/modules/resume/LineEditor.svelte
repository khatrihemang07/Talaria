<!-- One line of a page: its words, taking it out, or putting one that did not fit in its place. -->
<script lang="ts">
  import { onMount } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import type { BodyHost } from '../../lib/modules/types';
  import { useApp } from '../../shell/store.svelte';
  import { grow } from '../../shell/grow';
  import { marked, parse, retype, toggle } from './bold';
  import { acts } from './adapter';
  import { changer } from './change.svelte';
  import { inSight } from './inline';
  import Rich from './Rich.svelte';
  import type { ResumeLine, ResumePage } from './types';

  let { page, line, host, close }: { page: ResumePage; line: ResumeLine; host: BodyHost; close: (removed?: boolean) => void } =
    $props();
  const change = changer(useApp());

  const key = $derived(`resume:line:${page.id}:${line.id}`);
  /** Held with its marks; edited as plain text, with what is bold beside it. */
  const text = $derived(host.draft(key) ?? line.text);
  const shown = $derived(parse(text));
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
  async function done(act: { name: string; input: unknown }, removed = false) {
    if (!(await change.run(act))) return;
    host.setDraft(key, undefined);
    close(removed);
  }
  /** What was selected as typing began: it says what the typing took the place of. */
  let selected: [number, number] | undefined;
  function typing() {
    selected = box && box.selectionEnd > box.selectionStart ? [box.selectionStart, box.selectionEnd] : undefined;
  }
  function typed(value: string) {
    host.setDraft(key, marked(retype(shown, value, selected)));
    selected = undefined;
  }
  function bold() {
    if (!box) return;
    const { selectionStart, selectionEnd } = box;
    host.setDraft(key, marked(toggle(shown, selectionStart, selectionEnd)));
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
      // Closes and keeps what was typed; Cancel is what throws it away.
      close();
    }
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<form class="r-editor r-inline" {@attach inSight} aria-label="Edit line" bind:this={root} onsubmit={save} onkeydown={keys}>
  {#if shown.bold.length}<p class="sub r-preview"><Rich {text} /></p>{/if}
  <textarea class="field" rows="2" aria-label="Line under {line.under}" bind:this={box} value={shown.text} use:grow={shown.text} onbeforeinput={typing} oninput={(e) => typed(e.currentTarget.value)}></textarea>
  {#if change.refused}<p class="err" role="alert">{change.refused}</p>{/if}
  <div class="actions">
    <button type="submit" class="btn primary" disabled={change.off || !text.trim()}>Save</button>
    <button type="button" class="btn" onclick={cancel}>Cancel</button>
    <!-- A mouse press must not take the selection from the box. -->
    <button type="button" class="btn plain" title="Bold what is selected" onmousedown={(e) => e.preventDefault()} onclick={bold}><b>Bold</b></button>
    <span class="grow"></span>
    {#if spare.length}
      <button type="button" class="btn plain" aria-expanded={choosing} onclick={() => (choosing = !choosing)}>Use another</button>
    {/if}
    <!-- The headline always stays. -->
    {#if line.id !== 'headline'}
      <button type="button" class="btn plain r-danger" disabled={change.off} onclick={() => done(acts.lineRemove(page.id, line.id), true)}>Take out</button>
    {/if}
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
