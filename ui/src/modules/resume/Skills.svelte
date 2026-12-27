<!-- Settings: the user's skills, and the close ones a resume may list. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import Switch from '../../lib/design/Switch.svelte';
  import { SETTING } from '../../shell/setting-names';
  import { useApp } from '../../shell/store.svelte';
  import { acts } from './adapter';
  import { changer } from './change.svelte';
  import type { ResumeSkills } from './types';
  import { counted } from './words';

  let { skills }: { skills: ResumeSkills } = $props();
  const change = changer(useApp());

  /** More than this are worth filtering. */
  const MANY = 15;
  let filter = $state('');
  let heading = $state<HTMLElement>();
  let name = $state('');
  const words = $derived(skills.skills.length > MANY ? filter.trim().toLowerCase() : '');
  const shown = $derived(skills.skills.filter((s) => s.name.toLowerCase().includes(words)));

  async function add(event: SubmitEvent) {
    event.preventDefault();
    if (name.trim() && (await change.run(acts.skillSave(name.trim())))) name = '';
  }
</script>

<div class="group" data-set={SETTING.resumeSkills}>
  <h3 class="sr" tabindex="-1" data-heading bind:this={heading}>Skills</h3>
  {#if skills.skills.length > MANY}
    <input class="field" type="search" autocomplete="off" placeholder="Filter skills" aria-label="Filter skills" bind:value={filter} />
  {/if}
  <ul class="r-skills" aria-label="Your skills">
    {#each shown as skill (skill.name)}
      <li>
        <span class="grow">
          <b>{skill.name}</b>
          <small>{skill.highlights ? counted(skill.highlights, 'highlight') : 'No highlight shows it'}</small>
        </span>
        {#if skill.told}
          <button type="button" class="ibtn" aria-label="Remove {skill.name}" title="Remove" disabled={change.off} onclick={() => change.run(acts.skillRemove(skill.name), () => heading)}><Icon name="close" /></button>
        {/if}
      </li>
    {:else}
      <li class="sub">{words ? 'No skill matches.' : 'None yet. They come from what you tell it.'}</li>
    {/each}
  </ul>
  <form class="r-answer" onsubmit={add}>
    <input class="field" autocomplete="off" enterkeyhint="done" aria-label="A skill of yours" placeholder="A skill of yours" bind:value={name} />
    <button type="submit" class="btn" disabled={change.off || !name.trim()}>Add</button>
  </form>
  {#if change.refused}<p class="err" role="alert">{change.refused}</p>{/if}
</div>

{#if skills.stretched.length}
  <div class="group">
    <h3>Close skills</h3>
    <p class="sub">You have not used these. A tailored resume may list them as skills, never as work you did.</p>
    {#each skills.stretched as skill (skill.name)}
      <!-- Pressing anywhere on the row presses the switch, which stays the one control. -->
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <div class="set" onclick={(e) => { if (!(e.target as Element).closest('button') && !change.off) void change.run(acts.skillStrike(skill.name, !skill.struck)); }}>
        <span class="l"><b>{skill.name}</b><small>{skill.why}</small></span>
        <Switch label="List {skill.name}" checked={!skill.struck} disabled={change.off} onchange={(on) => change.run(acts.skillStrike(skill.name, !on))} />
      </div>
    {/each}
  </div>
{/if}
