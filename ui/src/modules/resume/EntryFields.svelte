<!-- The details of an entry, as they are being written. -->
<script lang="ts" module>
  import type { ResumeEntry, ResumeEntryInput, ResumeEntryKind } from './types';

  export type EntryValue = {
    kind: ResumeEntryKind;
    name: string;
    role: string;
    place: string;
    startMonth: string;
    startYear: string;
    endMonth: string;
    endYear: string;
    current: boolean;
    link: string;
    repo: string;
  };

  const split = (date: string | null) => {
    const [year = '', month = ''] = (date ?? '').split('-');
    return { year, month };
  };

  export function entryValue(entry: ResumeEntry | null): EntryValue {
    const start = split(entry?.start ?? null);
    const end = split(entry?.end ?? null);
    return {
      kind: entry?.kind ?? 'job',
      name: entry?.name ?? '',
      role: entry?.role ?? '',
      place: entry?.place ?? '',
      startMonth: start.month,
      startYear: start.year,
      endMonth: end.month,
      endYear: end.year,
      current: entry?.current ?? false,
      link: entry?.link ?? '',
      repo: entry?.repo ?? '',
    };
  }

  const date = (year: string, month: string) =>
    year ? [year, month].filter(Boolean).join('-') : null;
  const half = (year: string, month: string) => !!(year || month) && !/^\d{4}$/.test(year);

  /** Why it cannot be saved yet, if it cannot. */
  export function wrong(v: EntryValue): { field: string; message: string } | null {
    if (!v.name.trim()) return { field: 'resume-entry-name', message: 'Say what it is called.' };
    if (half(v.startYear, v.startMonth))
      return { field: 'resume-entry-start', message: 'Give a year of four digits. The month may be left out.' };
    if (!v.current && half(v.endYear, v.endMonth))
      return { field: 'resume-entry-end', message: 'Give a year of four digits. The month may be left out.' };
    return null;
  }

  export const inputOf = (id: string | null, v: EntryValue): ResumeEntryInput => ({
    id,
    kind: v.kind,
    name: v.name.trim(),
    role: v.role.trim(),
    place: v.place.trim(),
    start: date(v.startYear, v.startMonth),
    end: v.current ? null : date(v.endYear, v.endMonth),
    current: v.current,
    link: v.link.trim(),
    repo: v.repo.trim() || null,
  });
</script>

<script lang="ts">
  import Switch from '../../lib/design/Switch.svelte';
  import { useApp } from '../../shell/store.svelte';
  import { ENTRY_KINDS, MONTHS } from './words';

  let { value, set, problem }: { value: EntryValue; set: (patch: Partial<EntryValue>) => void; problem: { field: string | null; message: string } | null } =
    $props();

  const NAME: Record<ResumeEntryKind, [string, string]> = {
    job: ['Company', 'Role'],
    research: ['Lab or institute', 'Role'],
    project: ['Project', 'What it is'],
    education: ['School', 'Degree'],
    position: ['Organisation', 'Position'],
    achievement: ['Achievement', 'Given by'],
  };
  const app = useApp();
  // Only a Mac has folders for it to read.
  const mac = $derived((app.engine?.platform ?? 'macos') === 'macos');
  const invalid = (field: string) => (problem?.field === field ? problem.message : '');
  const month = (n: number) => String(n + 1).padStart(2, '0');
</script>

<label>
  <span class="label">Kind</span>
  <select class="field" value={value.kind} onchange={(e) => set({ kind: e.currentTarget.value as ResumeEntryKind })}>
    {#each Object.entries(ENTRY_KINDS) as [kind, name] (kind)}<option value={kind}>{name}</option>{/each}
  </select>
</label>
<div>
  <label class="label" for="resume-entry-name">{NAME[value.kind][0]}</label>
  <input class="field" id="resume-entry-name" data-first autocomplete="off" aria-invalid={invalid('resume-entry-name') ? true : undefined} value={value.name} oninput={(e) => set({ name: e.currentTarget.value })} />
  {#if invalid('resume-entry-name')}<div class="err" role="alert" data-problem>{invalid('resume-entry-name')}</div>{/if}
</div>
<label>
  <span class="label">{NAME[value.kind][1]}</span>
  <input class="field" autocomplete="off" value={value.role} oninput={(e) => set({ role: e.currentTarget.value })} />
</label>
<label>
  <span class="label">Place</span>
  <input class="field" autocomplete="off" value={value.place} oninput={(e) => set({ place: e.currentTarget.value })} />
</label>
{#each [['From', 'start', value.startMonth, value.startYear], ['To', 'end', value.endMonth, value.endYear]] as const as [label, side, m, year] (side)}
  <fieldset class="r-date" disabled={side === 'end' && value.current}>
    <legend class="label">{label}</legend>
    <select class="field" id="resume-entry-{side}" aria-label="{label} month" value={m} onchange={(e) => set({ [`${side}Month`]: e.currentTarget.value })}>
      <option value="">Month</option>
      {#each MONTHS as name, i (name)}<option value={month(i)}>{name}</option>{/each}
    </select>
    <input class="field short" aria-label="{label} year" inputmode="numeric" maxlength="4" autocomplete="off" placeholder="Year" value={year} oninput={(e) => set({ [`${side}Year`]: e.currentTarget.value.trim() })} />
    {#if invalid(`resume-entry-${side}`)}<span class="err" role="alert" data-problem>{invalid(`resume-entry-${side}`)}</span>{/if}
  </fieldset>
{/each}
<div class="set">
  <span class="l"><b>Still there</b></span>
  <Switch label="Still there" checked={value.current} onchange={(current) => set({ current })} />
</div>
<label>
  <span class="label">Link</span>
  <input class="field" type="url" autocomplete="off" autocapitalize="off" spellcheck="false" value={value.link} oninput={(e) => set({ link: e.currentTarget.value })} />
</label>
{#if mac}
  <label>
    <span class="label">Repository folder on your Mac</span>
    <input class="field" autocomplete="off" autocapitalize="off" spellcheck="false" placeholder="~/Code/your-project" value={value.repo} oninput={(e) => set({ repo: e.currentTarget.value })} />
  </label>
{/if}
