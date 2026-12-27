<!-- The Table: two strips that filter, one line of tools, and every job. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import { type ApplyData, NEW } from './adapter';
  import Jobs from './Jobs.svelte';
  import Strips from './Strips.svelte';
  import Toolbar from './Toolbar.svelte';
  import { em, listInput, USEFUL, viewOf } from './view';

  let { host }: { host: ScreenHost } = $props();
  const data = $derived(host.data<ApplyData>());
  const list = $derived(data.list);
  const view = $derived(viewOf(host.view()));
  /** The rows shown are not yet the ones asked for. */
  const stale = $derived(JSON.stringify(data.input) !== JSON.stringify(listInput(view)));
  const none = $derived(
    !!list && !stale && Object.values(list.stages).every((n) => n === 0),
  );
  /** The room there is, and what a table needs to be worth having, in its own type. */
  let room = $state(0);
  let needed = $state(0);
  const cards = $derived(host.phone || (room > 0 && needed > room));
  /** Said to a screen reader, such as where a moved job landed. */
  let said = $state('');
</script>

<div class="fitruler" aria-hidden="true" bind:clientWidth={room}>
  <div style="width:{em(USEFUL)}" bind:offsetWidth={needed}></div>
</div>
{#if !list}
  <p class="quiet" role="status">{host.off ? 'That is not in the saved copy.' : 'Reading your jobs'}</p>
{:else if none}
  <div class="first">
    <h2>Paste links to jobs you want</h2>
    <p>Talaria opens each posting, fills the form from your profile and resume, and sends it. It asks only what it does not know.</p>
    <ol>
      <li>Add one link or many. They wait until you start them.</li>
      <li>Start them all, or pick a few. One runs at a time.</li>
      <li>Watch it work, or come back later to see what needs you.</li>
    </ol>
    <button type="button" class="btn primary" disabled={host.off} onclick={() => host.open(NEW)}><Icon name="plus" />Add links</button>
  </div>
{:else}
  <Strips {host} {list} {view} />
  <Toolbar {host} {view} {cards} />
  {#if stale && host.off}
    <p class="quiet" role="status">That is not in the saved copy.</p>
  {/if}
  <Jobs {host} {data} {view} {stale} {cards} say={(words) => (said = words)} />
  {#if list.next}
    <div class="more"><button type="button" class="btn" disabled={host.off} onclick={() => host.showMore()}>Show more</button></div>
  {/if}
{/if}
<div class="sr" aria-live="polite">{said}</div>
