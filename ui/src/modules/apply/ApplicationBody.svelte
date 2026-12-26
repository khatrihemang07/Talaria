<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import type { BodyHost } from '../../lib/modules/types';
  import { grow } from '../../shell/grow';
  import { type Application, type ApplicationDetail, labelOf, type Status } from './adapter';

  let {
    application: a,
    mailOn,
    host,
  }: { application: Application | ApplicationDetail; mailOn: boolean; host: BodyHost } = $props();
  const prepared = $derived(a.status === 'needs_approval' && 'match' in a ? a : null);
  const key = $derived(`apply:note:${a.id}`);
  const value = $derived(host.draft(key) ?? prepared?.note ?? '');
  const LINES: Record<Status, string> = {
    needs_approval: 'Waiting for your approval.',
    interview: 'They asked to meet.',
    in_review: 'The company has your application. Nothing for you to do.',
    applied: 'Sent and waiting to hear back. Nothing for you to do.',
    skipped: 'You skipped this role.',
  };
</script>

{#if prepared}
  <div>
    <span class="label">Why it matches</span>
    <ul class="facts">
      {#each prepared.match as fact (fact)}<li><Icon name="check" /><span>{fact}</span></li>{/each}
      {#if prepared.gap}<li class="gapline"><Icon name="alert" /><span>Gap: {prepared.gap}</span></li>{/if}
    </ul>
  </div>
  <div>
    <label class="label" for="note-{a.id}">Cover note</label>
    <textarea class="field" rows="3" id="note-{a.id}" {value} use:grow={value} oninput={(e) => host.setDraft(key, e.currentTarget.value)}></textarea>
  </div>
{:else}
  <p>{LINES[a.status]}{a.status === 'interview' && mailOn ? ' Their message is in Mail.' : ''}</p>
  <dl class="dl">
    <dt>Status</dt><dd>{labelOf(a.status)}</dd>
    <dt>Last change</dt><dd>{a.at}</dd>
    <dt>Place</dt><dd>{a.place}</dd>
  </dl>
{/if}
