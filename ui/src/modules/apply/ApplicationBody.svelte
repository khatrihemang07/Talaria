<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import type { BodyHost } from '../../lib/modules/types';
  import { grow } from '../../shell/grow';
  import type { Application, Status } from './adapter';

  let { application: a, host }: { application: Application; host: BodyHost } = $props();
  const ask = $derived(a.status === 'Needs approval');
  const key = $derived(`apply:note:${a.id}`);
  const value = $derived(host.draft(key) ?? a.note ?? '');
  const LINES: Record<Status, string> = {
    'Needs approval': 'Waiting for your approval.',
    Interview: 'They asked to meet. Their message is in Mail.',
    'In review': 'The company has your application. Nothing for you to do.',
    Applied: 'Sent and waiting to hear back. Nothing for you to do.',
    Skipped: 'You skipped this role.',
  };
</script>

{#if a.match}
  <div>
    <span class="label">Why it matches</span>
    <ul class="facts">
      {#each a.match as fact (fact)}<li><Icon name="check" /><span>{fact}</span></li>{/each}
      {#if a.gap}<li class="gapline"><Icon name="alert" /><span>Gap: {a.gap}</span></li>{/if}
    </ul>
  </div>
  <div>
    <label class="label" for="note-{a.id}">Cover note</label>
    <textarea class="field" rows="3" id="note-{a.id}" {value} use:grow={value} readonly={!ask} oninput={(e) => host.setDraft(key, e.currentTarget.value)}></textarea>
  </div>
  {#if !ask}<p class="okt">{a.status === 'Skipped' ? 'You skipped this role.' : 'Approved and queued to send.'}</p>{/if}
{:else}
  <p>{LINES[a.status]}</p>
  <dl class="dl">
    <dt>Status</dt><dd>{a.status}</dd>
    <dt>Last change</dt><dd>{a.at}</dd>
    <dt>Place</dt><dd>{a.place}</dd>
  </dl>
{/if}
