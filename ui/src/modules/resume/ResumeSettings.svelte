<!-- Resume's settings. Each part stands alone, so that it can become a page of its own. -->
<script lang="ts">
  import { useApp } from '../../shell/store.svelte';
  import AboutYou from './AboutYou.svelte';
  import type { ResumeData } from './adapter';
  import Kinds from './Kinds.svelte';
  import Skills from './Skills.svelte';

  const app = useApp();
  const data = $derived(app.moduleData('resume') as ResumeData);
</script>

{#if !data.about || !data.skills || !data.overview}
  <p class="sub" role="status">{app.offline ? 'Shown when your Mac answers.' : 'Reading'}</p>
{:else}
  <AboutYou about={data.about} />
  <Kinds kinds={data.overview.general} />
  <Skills skills={data.skills} />
{/if}
