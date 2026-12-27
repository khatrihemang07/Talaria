<!-- An entry written by hand, kept as a draft until it is added. -->
<script lang="ts">
  import type { BodyHost } from '../../lib/modules/types';
  import EntryFields, { type EntryValue, entryValue } from './EntryFields.svelte';

  let { draftKey, host }: { draftKey: string; host: BodyHost } = $props();
  const value = $derived<EntryValue>({ ...entryValue(null), ...JSON.parse(host.draft(draftKey) || '{}') });
  function set(patch: Partial<EntryValue>) {
    host.setDraft(draftKey, JSON.stringify({ ...value, ...patch }));
    host.clearProblem();
  }
</script>

<div class="r-form">
  <EntryFields {value} {set} problem={host.problem} />
</div>
