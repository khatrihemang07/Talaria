<!-- The facts forms are answered from: conflicts to settle, gaps to fill, then each by its group. -->
<script lang="ts">
  import { tick } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import { SETTING } from '../../shell/setting-names';
  import { acts } from './adapter';
  import type { Changer } from './change.svelte';
  import FactForm from './FactForm.svelte';
  import type { ApplyFact, ApplyProfile } from './types';

  let { profile, change }: { profile: ApplyProfile; change: Changer } = $props();

  /** A gap or a settled conflict has no heading of its own yet. */
  const OTHER = 'Other';
  const groups = $derived.by(() => {
    const out = new Map<string, ApplyFact[]>();
    for (const fact of profile.facts) out.set(fact.group, [...(out.get(fact.group) ?? []), fact]);
    return [...out];
  });
  /** The fact being edited, or '' for a new one. */
  let editing = $state<string | null>(null);
  let filled = $state<Record<string, string>>({});
  let root = $state<HTMLElement>();

  async function done(id: string) {
    editing = null;
    await tick();
    root?.querySelector<HTMLElement>(`[data-fact="${id}"]`)?.focus();
  }

  function settle(name: string, value: string) {
    const known = profile.facts.find((f) => f.name === name && !f.company);
    void change.run(
      acts.factSave({
        id: known?.id ?? null,
        name,
        value,
        group: known?.group ?? OTHER,
        company: null,
      }),
    );
  }

  async function fill(name: string) {
    const value = filled[name]?.trim();
    if (!value) return;
    const saved = await change.run(
      acts.factSave({ id: null, name, value, group: OTHER, company: null }),
    );
    if (saved) delete filled[name];
  }
</script>

<div class="profile" data-set={SETTING.applyProfile} bind:this={root}>
  <div class="group">
    <h3>Profile</h3>
    <p class="sub">What forms are answered from. Each fact is kept once.</p>
  </div>

  {#if profile.conflicts.length}
    <div class="group">
      <h4 class="label">Which is right?</h4>
      {#each profile.conflicts as conflict (conflict.name)}
        <div class="set col">
          <b>{conflict.name}</b>
          <div class="chips">
            {#each conflict.values as value (value)}
              <button type="button" class="chip" disabled={change.off} onclick={() => settle(conflict.name, value)}>{value}</button>
            {/each}
          </div>
        </div>
      {/each}
    </div>
  {/if}

  {#if profile.gaps.length}
    <div class="group">
      <h4 class="label">Forms ask for these, and your profile does not say</h4>
      {#each profile.gaps as gap (gap)}
        <form class="set gap" onsubmit={(e) => { e.preventDefault(); void fill(gap); }}>
          <label class="l" for="gap-{gap}"><b>{gap}</b></label>
          <input class="field" id="gap-{gap}" autocomplete="off" enterkeyhint="done" bind:value={filled[gap]} />
          <button type="submit" class="btn" aria-label="Save {gap}" disabled={change.off || !filled[gap]?.trim()}>Save</button>
        </form>
      {/each}
    </div>
  {/if}

  {#each groups as [group, facts] (group)}
    <div class="group">
      <h4 class="label">{group}</h4>
      {#each facts as fact (fact.id)}
        {#if editing === fact.id}
          <FactForm {fact} {change} groups={groups.map((g) => g[0])} done={() => done(fact.id)} />
        {:else}
          <button type="button" class="set fact" data-fact={fact.id} onclick={() => (editing = fact.id)}>
            <span class="l">
              <b>{fact.name}</b>
              <small>{fact.value}{fact.company ? ` (for ${fact.company} only)` : ''}</small>
            </span>
            <span class="chev"><Icon name="chevron" /></span>
          </button>
        {/if}
      {/each}
    </div>
  {/each}

  <div class="group">
    {#if editing === ''}
      <FactForm fact={null} {change} groups={groups.map((g) => g[0])} done={() => (editing = null)} />
    {:else}
      <div class="actions"><button type="button" class="btn" disabled={change.off} onclick={() => (editing = '')}>Add a fact</button></div>
    {/if}
  </div>
</div>
