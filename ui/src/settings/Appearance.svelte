<script lang="ts">
  import Segmented from '../lib/design/Segmented.svelte';
  import { arrowStep } from '../lib/design/radio';
  import Switch from '../lib/design/Switch.svelte';
  import type { CoreSettings } from '../lib/client/bindings';
  import FigureEditor from '../home/FigureEditor.svelte';
  import { useApp } from '../shell/store.svelte';
  import { type Light, LIGHTS } from '../shell/landscape';
  import Row from './Row.svelte';
  import { useSaved } from './saved.svelte';

  const app = useApp();
  const saved = useSaved();
  const THEMES = [
    { value: 'system', label: 'System' },
    { value: 'light', label: 'Light' },
    { value: 'dark', label: 'Dark' },
  ];
  const cap = (t: string) => t.charAt(0).toUpperCase() + t.slice(1);
  async function set(name: string, patch: Partial<CoreSettings>) {
    if (await app.set(patch)) saved.flash(name);
  }
  const pick = (light: Light) => set('Landscape light', { scene: light });
</script>

<div class="group">
  <Row name="Theme" help="System follows your device" column>
    {#snippet control()}
      <Segmented label="Theme" options={THEMES} value={app.settings.theme} onchange={(v) => set('Theme', { theme: v as CoreSettings['theme'] })} />
    {/snippet}
  </Row>
  <Row name="Landscape light" help="The view across the top of each screen" column>
    {#snippet control()}
      <div class="tods" role="radiogroup" aria-label="Landscape light">
        {#each LIGHTS as light, i (light)}
          <button
            type="button"
            role="radio"
            aria-checked={app.light === light}
            tabindex={app.light === light ? 0 : -1}
            onclick={() => pick(light)}
            onkeydown={(e) => arrowStep(e, i, LIGHTS.length, (n) => pick(LIGHTS[n]!))}
          >
            <!-- Each card takes the palette of its own light from the same rules as the band. -->
            <span class="art" aria-hidden="true" data-theme={app.theme} data-tod={light}>
              <svg viewBox="0 0 120 56" preserveAspectRatio="none">
                <rect width="120" height="56" /><rect y="24" width="120" height="32" />
                <path d="M0 40 24 30 46 38 78 26 120 40V56H0Z" /><path d="M0 50 30 40 62 50 92 42 120 50V56H0Z" />
              </svg>
            </span>
            {cap(light)}
          </button>
        {/each}
      </div>
      <div class="set" style="padding:0;min-height:44px">
        <span class="l">Follow the time of day</span>
        <Switch label="Follow the time of day" checked={app.settings.scene === 'follow'} onchange={(v) => set('Landscape light', { scene: v ? 'follow' : app.light })} />
      </div>
    {/snippet}
  </Row>
</div>
{#if app.figureIds.length}
  <div class="group">
    <h3>Home</h3>
    <Row name="Home figures" help="The panel beside what is waiting">
      {#snippet control()}
        <Switch label="Show figures panel" checked={!app.settings.figuresCollapsed} onchange={(v) => set('Home figures', { figuresCollapsed: !v })} />
      {/snippet}
    </Row>
    <FigureEditor />
  </div>
{/if}
