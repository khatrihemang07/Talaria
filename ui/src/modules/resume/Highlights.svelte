<!-- Highlights under the entry they belong to, what is new or changed first. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import type { BodyHost } from '../../lib/modules/types';
  import { entryId } from './adapter';
  import HighlightCard from './HighlightCard.svelte';
  import type { ResumeEntry, ResumeHighlight } from './types';
  import { entriesFreshFirst, freshFirst, joined, steady } from './words';

  let { entries, first, working, host }: { entries: ResumeEntry[]; first?: string; working: boolean; host: BodyHost } =
    $props();
  const ordered = steady<ResumeEntry>((list) => entriesFreshFirst(list, first));
  const within = new Map<string, ReturnType<typeof steady<ResumeHighlight>>>();
  const highlightsOf = (entry: ResumeEntry) => {
    const order = within.get(entry.id) ?? steady<ResumeHighlight>(freshFirst);
    within.set(entry.id, order);
    return order(entry.highlights);
  };
  const shown = $derived(
    ordered(entries)
      .filter((e) => e.highlights.length || e.id === first)
      .map((entry) => ({ ...entry, highlights: highlightsOf(entry) })),
  );
</script>

{#if working}
  <!-- Holds the place of what is coming, so that little moves when it arrives. -->
  <div class="r-hl r-coming" role="status">
    <p><span class="spin" aria-hidden="true"></span> Working out your highlights</p>
    <i aria-hidden="true"></i><i aria-hidden="true"></i><i aria-hidden="true"></i>
  </div>
{/if}
{#each shown as entry (entry.id)}
  <section aria-label={entry.name} class="r-group">
    <h3>
      <button type="button" class="r-entry" data-opener onclick={() => host.run({ label: entry.name, open: { module: 'resume', id: entryId(entry.id) } })}>
        <span>{entry.name}<small>{joined(entry.role, entry.dates)}</small></span>
        <Icon name="chevron" />
      </button>
    </h3>
    {#each entry.highlights as highlight (highlight.id)}
      <HighlightCard {highlight} {host} />
    {:else}
      <p class="sub">No highlights yet.</p>
    {/each}
  </section>
{:else}
  {#if !working}
    <div class="r-none">
      <b>Highlights appear here</b>
      <p class="sub">Each one shows how it was before, what you did, with what and the result, so you can see what was understood.</p>
    </div>
  {/if}
{/each}
