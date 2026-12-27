<!-- The facts forms are answered from: conflicts to settle, gaps to fill, then each by its group. -->
<script lang="ts">
  import { tick } from 'svelte';
  import Icon from '../../lib/design/Icon.svelte';
  import { SETTING } from '../../shell/setting-names';
  import { counted } from '../../shell/words';
  import { acts } from './adapter';
  import type { Changer } from './change.svelte';
  import FactForm from './FactForm.svelte';
  import type { ApplyProfile } from './types';
  import { byGroup, conflictValue } from './words';

  let { profile, change }: { profile: ApplyProfile; change: Changer } = $props();

  /** A gap or a settled conflict has no heading of its own yet. */
  const OTHER = 'Other';
  /** More facts than this are worth filtering. */
  const MANY = 15;
  let filter = $state('');
  const words = $derived(profile.facts.length > MANY ? filter.trim().toLowerCase() : '');
  const names = $derived(byGroup(profile.facts).map(([group]) => group));
  const groups = $derived(
    byGroup(
      words
        ? profile.facts.filter((f) =>
            `${f.name} ${f.value} ${f.group} ${f.company ?? ''}`.toLowerCase().includes(words),
          )
        : profile.facts,
    ),
  );
  /** The groups the user has unfolded; a filter unfolds all it finds. */
  let unfolded = $state<Record<string, boolean>>({});
  /** The fact being edited, or '' for a new one. */
  let editing = $state<string | null>(null);
  let filled = $state<Record<string, string>>({});
  let root = $state<HTMLElement>();

  async function done(id: string) {
    editing = null;
    await tick();
    // A new fact has no row to go back to, so its button.
    root?.querySelector<HTMLElement>(id ? `[data-fact="${id}"]` : '[data-add]')?.focus();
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
  <div>
    <!-- The subpage's header already shows the title. -->
    <h3 class="sr">Profile</h3>
    <p class="sub">What forms are answered from. Each fact is kept once.</p>
  </div>

  {#if profile.conflicts.length}
    <div class="group">
      <h4 class="label">Which is right?</h4>
      {#each profile.conflicts as conflict (conflict.name)}
        <div class="set col">
          <b>{conflict.name}</b>
          <div class="chips">
            {#each conflict.values as marked (marked)}
              {@const { value, used } = conflictValue(marked)}
              <button type="button" class="chip" aria-pressed={used} disabled={change.off} onclick={() => settle(conflict.name, value)}>
                {#if used}<Icon name="check" />{/if}{value}
              </button>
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

  {#if profile.facts.length > MANY}
    <input class="field" type="search" autocomplete="off" enterkeyhint="search" placeholder="Filter facts" aria-label="Filter facts" bind:value={filter} />
  {/if}
  {#if words && !groups.length}<p class="sub" role="status">No fact matches.</p>{/if}
  {#if groups.length}
    <div class="group">
      {#each groups as [group, facts] (group)}
        <details class="fold" open={!!words || unfolded[group]} ontoggle={(e) => { if (!words) unfolded[group] = e.currentTarget.open; }}>
          <summary>{group}, {counted(facts.length, 'fact')}</summary>
          {#each facts as fact (fact.id)}
            {#if editing === fact.id}
              <FactForm {fact} {change} groups={names} done={() => done(fact.id)} />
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
        </details>
      {/each}
    </div>
  {/if}

  {#if editing === ''}
    <div class="group">
      <FactForm fact={null} {change} groups={names} done={() => done('')} />
    </div>
  {:else}
    <div class="actions"><button type="button" class="btn" data-add disabled={change.off} onclick={() => (editing = '')}>Add a fact</button></div>
  {/if}
  {#if change.refused}<p class="err" role="alert">{change.refused}</p>{/if}
</div>
