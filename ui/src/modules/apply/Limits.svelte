<!-- What rules a posting out. Each is saved as it is left. -->
<script lang="ts">
  import Switch from '../../lib/design/Switch.svelte';
  import Row from '../../settings/Row.svelte';
  import { SETTING } from '../../shell/setting-names';
  import { acts } from './adapter';
  import type { Changer } from './change.svelte';
  import type { ApplyLimits } from './types';

  let { limits, change }: { limits: ApplyLimits; change: Changer } = $props();

  type Field = 'maxYears' | 'graduationYear';
  /** What each number may be, and what to say of one that is not. */
  const ALLOWED: Record<Field, [number, number, string]> = {
    maxYears: [0, 60, 'Enter a number of years, such as 3.'],
    graduationYear: [1950, 2100, 'Enter a year, such as 2025.'],
  };
  let wrong = $state<Partial<Record<Field, string>>>({});
  const save = (patch: Partial<ApplyLimits>) =>
    change.run(acts.limitsSave({ ...limits, ...patch }));

  /** A number that can be meant, or nothing for no limit. */
  function numbered(field: Field, input: HTMLInputElement) {
    const text = input.value.trim();
    const [least, most, why] = ALLOWED[field];
    const next = text ? Number(text) : null;
    const fine = next === null || (/^\d+$/.test(text) && next >= least && next <= most);
    wrong[field] = fine ? '' : why;
    if (fine && next !== limits[field]) void save({ [field]: next });
  }
  function places(input: HTMLInputElement) {
    const next = input.value.split(',').map((p) => p.trim()).filter(Boolean);
    if (next.join() !== limits.places.join()) void save({ places: next });
  }
</script>

<div class="group" data-set={SETTING.applyLimits}>
  <!-- The subpage's header already shows the title. -->
  <h3 class="sr">Limits</h3>
  <p class="sub">A posting outside these stops, with the sentence that says so. Leave empty for no limit.</p>
  <Row name="Most years of experience" help="A posting asking for more is not for you" quiet>
    {#snippet control()}
      <input class="field short" inputmode="numeric" aria-label="Most years of experience" aria-invalid={wrong.maxYears ? true : undefined} value={limits.maxYears ?? ''} readonly={change.off} onchange={(e) => numbered('maxYears', e.currentTarget)} />
    {/snippet}
  </Row>
  {#if wrong.maxYears}<p class="err" role="alert">{wrong.maxYears}</p>{/if}
  <Row name="Places you can work" help="Countries and cities, with commas between" column quiet>
    {#snippet control()}
      <input class="field" autocomplete="off" aria-label="Places you can work" value={limits.places.join(', ')} readonly={change.off} onchange={(e) => places(e.currentTarget)} />
    {/snippet}
  </Row>
  <Row name="Remote jobs are fine" quiet>
    {#snippet control()}
      <Switch label="Remote jobs are fine" checked={limits.remote} disabled={change.off} onchange={(on) => save({ remote: on })} />
    {/snippet}
  </Row>
  <Row name="Year you graduated" quiet>
    {#snippet control()}
      <input class="field short" inputmode="numeric" aria-label="Year you graduated" aria-invalid={wrong.graduationYear ? true : undefined} value={limits.graduationYear ?? ''} readonly={change.off} onchange={(e) => numbered('graduationYear', e.currentTarget)} />
    {/snippet}
  </Row>
  {#if wrong.graduationYear}<p class="err" role="alert">{wrong.graduationYear}</p>{/if}
  {#if change.refused}<p class="err" role="alert">{change.refused}</p>{/if}
</div>
