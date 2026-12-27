<!-- Above the list: the way to tell it about work, the other two ways in, and what is worth adding. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import { useApp } from '../../shell/store.svelte';
  import { acts, NEW_ENTRY, NEW_TAILOR, NEW_TELL, tellId } from './adapter';
  import { changer } from './change.svelte';
  import type { ResumeGap } from './types';

  let { adding, telling }: { adding: ResumeGap[]; telling: boolean } = $props();
  const app = useApp();
  const dismissing = changer(app);
  const open = (id: string) => app.modal.open({ module: 'resume', id });

  let section = $state<HTMLElement>();
  let start = $state<HTMLElement>();
  function dismiss(id: string) {
    const at = adding.findIndex((g) => g.id === id);
    const next = (adding[at + 1] ?? adding[at - 1])?.id;
    void dismissing.run(acts.gapDismiss(id), () =>
      next
        ? section?.querySelector<HTMLElement>(`[data-gap="${next}"]`)
        : start?.querySelector<HTMLElement>('.r-tell'),
    );
  }
</script>

<div class="r-start" bind:this={start}>
  <button type="button" class="r-tell" data-opener onclick={() => open(NEW_TELL)}>
    <span class="grow">
      <b>Tell it about your work</b>
      <small>
        {#if telling}
          <span class="spin" aria-hidden="true"></span> Reading what you told it
        {:else}
          What you built, fixed or ran, in your own words
        {/if}
      </small>
    </span>
    <Icon name="chevron" />
  </button>
  <div class="r-ways">
    <button type="button" class="btn" onclick={() => open(NEW_TAILOR)}>Tailor for a job</button>
    <button type="button" class="btn plain" onclick={() => open(NEW_ENTRY)}>Add an entry by hand</button>
  </div>
</div>

{#if adding.length}
  <section aria-label="Worth adding" class="r-adding" bind:this={section}>
    <div class="sh"><h2>Worth adding</h2></div>
    <ul class="list">
      {#each adding as gap (gap.id)}
        <li class="r-gap">
          <button type="button" class="r-gaphit" data-opener data-gap={gap.id} onclick={() => open(tellId({ gap: gap.id }))}>
            <span class="ti">{gap.name}</span>
            <span class="sub">{gap.jobs} of your last {gap.of} jobs</span>
          </button>
          <button type="button" class="ibtn" aria-label="Dismiss {gap.name}" title="Dismiss" disabled={dismissing.off} onclick={() => dismiss(gap.id)}>
            <Icon name="close" />
          </button>
        </li>
      {/each}
    </ul>
  </section>
{/if}
