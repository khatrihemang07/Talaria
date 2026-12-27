<!-- What happened, in order: each action with what was put in. -->
<script lang="ts">
  import type { ApplyDoing } from './types';
  import { clock } from './words';

  let { doing, live = false }: { doing: ApplyDoing[]; live?: boolean } = $props();
</script>

<ol class="doing" aria-live={live ? 'polite' : undefined}>
  {#each doing as d, i (i)}
    <li class:bad={d.kind === 'trouble'} class:words={d.kind === 'words'} class:now={live && i === doing.length - 1}>
      <span class="when num">{clock(d.seconds)}</span>
      <div>
        <p>{d.text}</p>
        {#if d.given.length}
          <dl>
            {#each d.given as g, n (n)}
              <div><dt>{g.question}</dt><dd class="sel">{g.value}</dd></div>
            {/each}
          </dl>
        {/if}
      </div>
    </li>
  {/each}
</ol>
