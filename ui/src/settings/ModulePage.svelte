<script lang="ts">
  import { onDestroy, untrack } from 'svelte';
  import Segmented from '../lib/design/Segmented.svelte';
  import Switch from '../lib/design/Switch.svelte';
  import type { SettingDef, SettingValue } from '../lib/client/bindings';
  import { messageOf, useApp } from '../shell/store.svelte';
  import { blocked, prerequisiteLine } from './modules';
  import Row from './Row.svelte';
  import { useSaved } from './saved.svelte';

  let { id }: { id: string } = $props();
  const app = useApp();
  const saved = useSaved();

  const info = $derived(app.info(id));
  const on = $derived(!!info && info.status.state !== 'off');
  let values = $state.raw<Record<string, SettingValue> | null>(null);
  let failed = $state('');

  $effect(() => {
    if (!on) return;
    untrack(async () => {
      try {
        values = await app.client.call('module_settings_get', { id });
        failed = '';
      } catch (error) {
        failed = messageOf(error);
      }
    });
  });

  const groups = $derived.by(() => {
    const out = new Map<string, SettingDef[]>();
    for (const def of info?.settings ?? []) {
      const key = def.group ?? '';
      out.set(key, [...(out.get(key) ?? []), def]);
    }
    return [...out];
  });
  const valueOf = (def: SettingDef) => values?.[def.key] ?? def.control.default;

  async function save(def: SettingDef, value: SettingValue) {
    const ok = await app.attempt(async () => {
      values = await app.client.call('module_setting_set', { id, key: def.key, value });
      await app.refresh();
    });
    if (ok) saved.flash(def.label);
  }

  // Text is saved once typing pauses, and on the way out.
  const PAUSE = 500;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let pending: (() => void) | null = null;
  function flush() {
    clearTimeout(timer);
    const run = pending;
    pending = null;
    run?.();
  }
  function typed(def: SettingDef, value: string) {
    clearTimeout(timer);
    pending = () => void save(def, value);
    timer = setTimeout(flush, PAUSE);
  }
  onDestroy(flush);
</script>

{#if info}
  <div class="group">
    <Row name="{info.name} module" help={info.description}>
      {#snippet control()}
        <Switch label="{info.name} module" checked={on} disabled={blocked(info) || app.offline} onchange={(v) => app.setEnabled(id, v)} />
      {/snippet}
    </Row>
    <p class="sub">{prerequisiteLine(info)}</p>
    {#if info.status.state === 'failed'}<p class="err" role="alert">{info.status.reason}</p>{/if}
  </div>
  {#if on && failed}<p class="err" role="alert">{failed}</p>{/if}
  {#if on && values}
    {#each groups as [group, defs] (group)}
      <div class="group">
        {#if group}<h3>{group}</h3>{/if}
        {#each defs as def (def.key)}
          {@const control_ = def.control}
          <Row name={def.label} help={def.help} column={control_.type === 'text'}>
            {#snippet control()}
              {#if control_.type === 'toggle'}
                <Switch label={def.label} checked={valueOf(def) === true} disabled={app.offline} onchange={(v) => save(def, v)} />
              {:else if control_.type === 'choice' && control_.options.length <= 3}
                <Segmented label={def.label} options={control_.options} value={String(valueOf(def))} disabled={app.offline} onchange={(v) => save(def, v)} />
              {:else if control_.type === 'choice'}
                <select class="field" aria-label={def.label} value={valueOf(def)} disabled={app.offline} onchange={(e) => save(def, e.currentTarget.value)}>
                  {#each control_.options as o (o.value)}<option value={o.value}>{o.label}</option>{/each}
                </select>
              {:else if control_.multiline}
                <textarea class="field" rows="2" aria-label={def.label} placeholder={control_.placeholder ?? ''} value={String(valueOf(def))} readonly={app.offline} oninput={(e) => typed(def, e.currentTarget.value)} onblur={flush}></textarea>
              {:else}
                <input class="field" aria-label={def.label} placeholder={control_.placeholder ?? ''} value={String(valueOf(def))} readonly={app.offline} oninput={(e) => typed(def, e.currentTarget.value)} onblur={flush} />
              {/if}
            {/snippet}
          </Row>
        {/each}
      </div>
    {/each}
  {/if}
{/if}
