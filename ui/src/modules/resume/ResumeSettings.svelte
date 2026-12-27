<!-- Resume's settings: a row each leads to who you are, the kinds of role and your skills. -->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import LinkRow from '../../settings/LinkRow.svelte';
  import { SETTING } from '../../shell/setting-names';
  import { modulePane } from '../../shell/settings-index';
  import { useApp } from '../../shell/store.svelte';
  import AboutYou from './AboutYou.svelte';
  import type { ResumeData } from './adapter';
  import Kinds from './Kinds.svelte';
  import Skills from './Skills.svelte';
  import { summaries } from './words';

  let { subpage, rest }: { subpage: string | null; rest?: Snippet } = $props();
  const app = useApp();
  const data = $derived(app.moduleData('resume') as ResumeData);
  const read = $derived(
    data.about && data.skills && data.overview
      ? { about: data.about, skills: data.skills, kinds: data.overview.general }
      : null,
  );
  const summary = $derived(read && summaries(read.about, read.kinds, read.skills));
  const PARTS = [
    ['about', SETTING.resumeAbout],
    ['kinds', SETTING.resumeKinds],
    ['skills', SETTING.resumeSkills],
  ] as const;
</script>

{#if !read || !summary}
  <p class="sub" role="status">{app.offline ? 'Shown when your Mac answers.' : 'Reading'}</p>
  {#if !subpage}{@render rest?.()}{/if}
{:else if subpage === 'about'}
  <AboutYou about={read.about} />
{:else if subpage === 'kinds'}
  <Kinds kinds={read.kinds} />
{:else if subpage === 'skills'}
  <Skills skills={read.skills} />
{:else}
  {@render rest?.()}
  <div class="group">
    {#each PARTS as [part, name] (part)}
      <LinkRow to={modulePane('resume', part)} {name} summary={summary[part]} />
    {/each}
  </div>
{/if}
