<!-- What stands where something is still being read. -->
<script lang="ts"></script>

<div role="status" aria-label="Loading">
  {#each [62, 48, 55, 40, 58] as w (w)}
    <div class="skel" aria-hidden="true"><i></i><i style="width:{w}%"></i></div>
  {/each}
  <p class="quiet">Reaching your engine</p>
</div>
