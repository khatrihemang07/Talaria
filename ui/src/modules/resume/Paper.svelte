<script lang="ts">
  import type { Resume } from './adapter';

  let { document: doc }: { document: Resume['document'] } = $props();
</script>

<div class="paper">
  <div><h3>{doc.name}</h3><div>{doc.headline}</div></div>
  <div><h4>Summary</h4><p>{doc.summary}</p></div>
  <div><h4>Experience</h4><p>{doc.experience}</p></div>
  <div><h4>Skills</h4><p>{doc.skills}</p></div>
</div>
