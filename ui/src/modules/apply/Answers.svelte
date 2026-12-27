<!-- What went into one page's form, and where each answer came from. -->
<script lang="ts">
  import type { ApplyAnswer } from './types';
  import { BASIS } from './words';

  let { answers }: { answers: ApplyAnswer[] } = $props();
</script>

<dl class="answers">
  {#each answers as a (a.id)}
    <div>
      <dt>{a.question}</dt>
      <dd>
        <span class="sel">{a.value}</span>
        <span class="src">{a.consent ? 'Ticked' : BASIS[a.basis]}</span>
      </dd>
      {#if a.reason}<dd class="why sub">{a.reason}</dd>{/if}
    </div>
  {/each}
</dl>
