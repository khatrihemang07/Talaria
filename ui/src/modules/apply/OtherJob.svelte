<!-- The other jobs a mail could be about, or none of them. -->
<script lang="ts">
  import type { PanelHost } from '../../lib/modules/types';
  import { shortDate } from '../../shell/dates';
  import { acts } from './adapter';
  import type { ApplyRow } from './types';
  import { titleOf } from './words';

  let { host, mail, others }: { host: PanelHost; mail: string; others: ApplyRow[] } = $props();

  function place(job: string | null) {
    const { name, input } = acts.mailOther(mail, job);
    host.close();
    void host.act(name, input);
  }
</script>

<div class="popbody">
  <h3>Which job is it about?</h3>
  {#each others as r, i (r.id)}
    <button type="button" class="opt" data-first={i === 0 ? true : undefined} disabled={host.off} onclick={() => place(r.id)}>{titleOf(r)}{r.applied ? `, applied ${shortDate(r.applied.slice(0, 10))}` : ''}</button>
  {/each}
  <button type="button" class="opt" data-first={others.length ? undefined : true} disabled={host.off} onclick={() => place(null)}>None of these</button>
</div>
