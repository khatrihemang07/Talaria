<script lang="ts">
  import type { Resume } from './adapter';

  let { paper }: { paper: Resume['paper'] } = $props();
</script>

<div class="paper">
  <div><h3>{paper.name}</h3><div>{paper.title}</div></div>
  <div><h4>Summary</h4><p>{paper.summary}</p></div>
  <div><h4>Experience</h4><p>{paper.experience}</p></div>
  <div><h4>Skills</h4><p>{paper.skills}</p></div>
</div>
