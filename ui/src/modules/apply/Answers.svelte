<!-- What was answered for the user: what it chose itself first, the rest folded. -->
<script lang="ts">
  import type { ApplyAnswer } from './types';

  let { answers, consents, open }: { answers: ApplyAnswer[]; consents: string[]; open: boolean } =
    $props();

  const isChosen = (a: ApplyAnswer) => a.basis === 'supported' || a.basis === 'default';
  const picked = $derived(answers.filter(isChosen));
  const rest = $derived(answers.filter((a) => !isChosen(a)));
</script>

{#if picked.length}
  <section class="given" aria-label="Answers it chose">
    <span class="label">Answers it chose</span>
    <dl>
      {#each picked as a (a.id)}
        <div>
          <dt>{a.question}</dt>
          <dd class="sel">{a.value}</dd>
          {#if a.reason}<dd class="sub">{a.reason}</dd>{/if}
        </div>
      {/each}
    </dl>
  </section>
{/if}
{#if rest.length}
  <details class="fold given" {open}>
    <summary>{picked.length ? 'Other answers' : 'Answers'} ({rest.length})</summary>
    <dl>
      {#each rest as a (a.id)}
        <div>
          <dt>{a.question}</dt>
          <dd class="sel">{a.value}</dd>
        </div>
      {/each}
    </dl>
  </details>
{/if}
{#if consents.length}
  <div>
    <span class="label">Boxes it ticked</span>
    <ul class="facts">
      {#each consents as c, i (i)}<li><span>{c}</span></li>{/each}
    </ul>
  </div>
{/if}
