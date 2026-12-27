<!-- The posting in sections, the company's own version leading, the original kept. -->
<script lang="ts">
  import type { ApplyPosting } from './types';

  let { posting }: { posting: ApplyPosting } = $props();
  const lists = $derived(
    [
      { title: 'What you will do', items: posting.duties },
      { title: 'Must have', items: posting.must },
      { title: 'Nice to have', items: posting.nice },
    ].filter((l) => l.items.length),
  );
  /** Nothing has been made of it yet, so the posting's own words are all there is. */
  const plain = $derived(!posting.summary && !lists.length && !posting.company);
</script>

<section class="psec" aria-label="The job">
  <h2>The job</h2>
  {#if posting.differences.length}
    <div class="note">
      <b>The company's own page leads. Where the job board differs:</b>
      <ul class="bul">{#each posting.differences as d, i (i)}<li>{d}</li>{/each}</ul>
    </div>
  {/if}
  {#if posting.summary}<p class="sel">{posting.summary}</p>{/if}
  {#each lists as l (l.title)}
    <h3>{l.title}</h3>
    <ul class="bul sel">{#each l.items as item, i (i)}<li>{item}</li>{/each}</ul>
  {/each}
  {#if posting.skills.length}
    <h3>Skills</h3>
    <div class="tags">{#each posting.skills as s, i (i)}<span>{s}</span>{/each}</div>
  {/if}
  {#if posting.company}
    <h3>About the company</h3>
    <p class="sel">{posting.company}</p>
  {/if}
  {#if posting.original && plain}
    <p class="sel posting">{posting.original}</p>
  {:else if posting.original}
    <details class="fold">
      <summary>Original text of the posting</summary>
      <p class="sel posting">{posting.original}</p>
    </details>
  {/if}
</section>
