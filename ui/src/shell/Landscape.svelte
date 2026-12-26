<script lang="ts">
  import { scene, type SceneInput } from './landscape';

  let props: SceneInput = $props();
  const drawn = $derived(scene(props));
  const W = $derived(props.width);
  const H = $derived(props.height);
  const uid = $props.id();
</script>

<svg class="scene" aria-hidden="true" preserveAspectRatio="none" viewBox="0 0 {W} {H}">
  <defs>
    <linearGradient id="{uid}-sky" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" style="stop-color:var(--sky2);stop-opacity:0" />
      <stop offset=".45" style="stop-color:var(--sky2)" />
      <stop offset="1" style="stop-color:var(--sky3)" />
    </linearGradient>
    <linearGradient id="{uid}-fade" x1="0" y1="0" x2="1" y2="0">
      <stop offset="0" style="stop-color:var(--on-tile)" stop-opacity=".12" />
      <stop offset=".3" style="stop-color:var(--on-tile)" stop-opacity=".28" />
      <stop offset=".5" style="stop-color:var(--on-tile)" stop-opacity=".68" />
      <stop offset=".72" style="stop-color:var(--on-tile)" stop-opacity="1" />
    </linearGradient>
    <mask id="{uid}-melt" maskUnits="userSpaceOnUse" x="0" y="0" width={W} height={H}>
      <rect width={W} height={H} fill="url(#{uid}-fade)" />
    </mask>
  </defs>
  <g mask="url(#{uid}-melt)">
    <rect width={W} height={H} fill="url(#{uid}-sky)" />
    {#if drawn.sun}<circle cx={drawn.sun.x} cy={drawn.sun.y} r={drawn.sun.r} style="fill:var(--sun)" />{/if}
    {#each drawn.ridges as ridge, i (ridge.tone)}
      <path d={ridge.d} style="fill:var(--k{ridge.tone})" />
      {#if ridge.hazed}
        <!-- haze is the ridge's own shape, clear at the crest, so it never has a straight edge -->
        <linearGradient id="{uid}-haze{i}" gradientUnits="userSpaceOnUse" x1="0" x2="0" y1={ridge.crest} y2={H}>
          <stop offset="0" style="stop-color:var(--sky3);stop-opacity:0" />
          <stop offset=".3" style="stop-color:var(--sky3);stop-opacity:.08" />
          <stop offset=".65" style="stop-color:var(--sky3);stop-opacity:.28" />
          <stop offset="1" style="stop-color:var(--sky3);stop-opacity:.5" />
        </linearGradient>
        <path d={ridge.d} fill="url(#{uid}-haze{i})" />
      {/if}
    {/each}
  </g>
</svg>
