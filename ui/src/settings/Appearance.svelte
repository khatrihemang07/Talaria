<script lang="ts">
  import Segmented from '../lib/design/Segmented.svelte';
  import { arrowStep } from '../lib/design/radio';
  import Switch from '../lib/design/Switch.svelte';
  import type { CoreSettings } from '../lib/client/bindings';
  import FigureEditor from '../home/FigureEditor.svelte';
  import type { TextSize } from '../shell/fit';
  import { useApp } from '../shell/store.svelte';
  import { type Light, LIGHTS } from '../shell/landscape';
  import { SETTING } from '../shell/setting-names';
  import Row from './Row.svelte';
  import { useSettingSaver } from './saved.svelte';

  const app = useApp();
  const set = useSettingSaver();
  const THEMES = [
    { value: 'system', label: 'System' },
    { value: 'light', label: 'Light' },
    { value: 'dark', label: 'Dark' },
  ];
  const SIZES: { value: TextSize; label: string }[] = [
    { value: 'small', label: 'Small' },
    { value: 'standard', label: 'Standard' },
    { value: 'large', label: 'Large' },
    { value: 'extra_large', label: 'Extra large' },
  ];
  const cap = (t: string) => t.charAt(0).toUpperCase() + t.slice(1);
  const pick = (light: Light) => set(SETTING.light, { scene: light });
</script>

<div class="group">
  <Row name={SETTING.theme} help="System follows your device" column>
    {#snippet control()}
      <Segmented label="Theme" options={THEMES} value={app.settings.theme} onchange={(v) => set(SETTING.theme, { theme: v as CoreSettings['theme'] })} />
    {/snippet}
  </Row>
  <Row name={SETTING.textSize} help="On this device, on top of the system’s text size" column>
    {#snippet control()}
      <Segmented label="Text size" extra="pairs" options={SIZES} value={app.textSize} onchange={(v) => set(SETTING.textSize, { textSize: v as TextSize })} />
    {/snippet}
  </Row>
  <Row name={SETTING.light} help="The view across the top of each screen" column>
    {#snippet control()}
      <div class="tods" role="radiogroup" aria-label="Landscape light">
        {#each LIGHTS as light, i (light)}
          <button
            type="button"
            role="radio"
            disabled={app.offline}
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
      <Row name="Follow the time of day" quiet>
        {#snippet control()}
          <Switch disabled={app.offline} label="Follow the time of day" checked={app.settings.scene === 'follow'} onchange={(v) => set(SETTING.light, { scene: v ? 'follow' : app.light })} />
        {/snippet}
      </Row>
    {/snippet}
  </Row>
</div>
{#if app.figureIds.length}
  <div class="group">
    <h3>Home</h3>
    <Row name={SETTING.figures} help={app.mode === 'phone' ? 'The numbers under what is waiting' : 'The panel beside what is waiting'}>
      {#snippet control()}
        <Switch disabled={app.offline} label="Show figures panel" checked={!app.settings.figuresCollapsed} onchange={(v) => set(SETTING.figures, { figuresCollapsed: !v })} />
      {/snippet}
    </Row>
    <FigureEditor />
  </div>
{/if}
