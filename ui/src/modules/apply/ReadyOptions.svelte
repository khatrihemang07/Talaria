<!-- What can still be chosen for a job that has not started. -->
<script lang="ts">
  import Switch from '../../lib/design/Switch.svelte';
  import type { BodyHost } from '../../lib/modules/types';
  import { acts, type ApplyData } from './adapter';
  import type { ApplyJob } from './types';

  let { job, host }: { job: ApplyJob; host: BodyHost } = $props();

  const data = $derived(host.screen.data<ApplyData>());
  const resumes = $derived(data.profile?.resumes ?? []);
  const tailoring = $derived(!!data.list?.tailoring);
  const row = $derived(job.row);

  function change(patch: { review?: boolean; tailor?: boolean; resume?: string | null }) {
    const next = { id: row.id, review: row.review, tailor: row.tailor, resume: row.resume, ...patch };
    // A resume the user chose is sent as it is.
    if (next.resume) next.tailor = false;
    const { name, input } = acts.change(next);
    void host.screen.act(name, input);
  }
</script>

<div>
  <div class="set">
    <div class="l"><b>Review before sending</b><small>The form is filled, then waits for you.</small></div>
    <Switch label="Review before sending" checked={row.review} disabled={host.off} onchange={(on) => change({ review: on })} />
  </div>
  {#if tailoring && !row.resume}
    <div class="set">
      <div class="l"><b>Tailor the resume</b><small>Resume writes one for this posting.</small></div>
      <Switch label="Tailor the resume" checked={row.tailor} disabled={host.off} onchange={(on) => change({ tailor: on })} />
    </div>
  {/if}
  {#if resumes.length}
    <div class="set">
      <label class="l" for="apply-job-resume"><b>Resume</b></label>
      <select class="field" id="apply-job-resume" value={row.resume ?? ''} disabled={host.off} onchange={(e) => change({ resume: e.currentTarget.value || null })}>
        <option value="">{tailoring ? 'From Resume' : 'Best match first'}</option>
        {#each resumes as r (r.id)}<option value={r.id}>{r.name}</option>{/each}
      </select>
    </div>
  {/if}
</div>
