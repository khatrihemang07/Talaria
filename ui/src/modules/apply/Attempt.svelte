<!-- One attempt: its pages, and for the page chosen its pictures, actions and answers. -->
<script lang="ts">
  import { untrack } from 'svelte';
  import type { BodyHost } from '../../lib/modules/types';
  import Answers from './Answers.svelte';
  import Doing from './Doing.svelte';
  import Shot from './Shot.svelte';
  import Thumb from './Thumb.svelte';
  import type { ApplyAttempt } from './types';
  import { dollars } from '../../shell/words';
  import { lasted, STATES, STOPS, when } from './words';

  let { id, attempt, host, open }: { id: string; attempt: ApplyAttempt; host: BodyHost; open: boolean } =
    $props();

  let unfolded = $state(untrack(() => open));
  /** The page chosen; until then the last one that got answers, which says most. */
  let chosen = $state<number | null>(null);
  const page = $derived(
    attempt.pages.find((p) => p.number === chosen) ??
      [...attempt.pages].reverse().find((p) => p.answers.length) ??
      attempt.pages.at(-1),
  );
  const nth = $derived(attempt.pages.findIndex((p) => p === page) + 1);
  const result = $derived(
    attempt.byUser ? 'You stopped it' : attempt.stop ? STOPS[attempt.stop].title : STATES[attempt.state],
  );
  /** Red only for what went wrong, not for what waits for the user. */
  const bad = $derived(!!attempt.stop && STOPS[attempt.stop].tone === 'bad');
  const about = $derived(
    [when(attempt.at, host.screen.now.date), lasted(attempt.seconds), attempt.usd === null ? '' : `AI cost ${dollars(attempt.usd)}`]
      .filter(Boolean)
      .join(' · '),
  );
</script>

<details class="attempt fold" bind:open={unfolded}>
  <summary><b>Attempt {attempt.number}</b><span class="result" class:bad class:ok={attempt.state === 'applied'}>{result}</span><span class="sub">{about}</span></summary>
  {#if unfolded}
    <p>{attempt.line}</p>
    {#if attempt.pages.length}
      <div class="pages2" role="group" aria-label="Pages of attempt {attempt.number}">
        <!-- Its own number runs over every attempt at the job; here they count from 1. -->
        {#each attempt.pages as p, i (p.number)}
          <button type="button" class="pg" aria-pressed={p.number === page?.number} onclick={() => (chosen = p.number)}>
            <Thumb {id} page={p} {host} />
            <span class="cap" title={p.title || p.site}>{i + 1}. {p.title || p.site}</span>
          </button>
        {/each}
      </div>
    {/if}
    {#if page}
      {#key page.number}
        <h3>{page.title || page.site}</h3>
        {#if page.before || page.after}
          <div class="shots">
            {#if page.before}<Shot {id} {host} page={page.number} {nth} after={false} label="Before filling" />{/if}
            {#if page.after}<Shot {id} {host} page={page.number} {nth} after label={page.before ? 'After filling' : 'What it saw'} />{/if}
          </div>
        {/if}
        <Doing doing={page.doing} />
        {#if page.answers.length}<Answers answers={page.answers} />{/if}
      {/key}
    {/if}
  {/if}
</details>
