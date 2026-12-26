<script lang="ts">
  import { onDestroy, untrack } from 'svelte';
  import Segmented from '../lib/design/Segmented.svelte';
  import Switch from '../lib/design/Switch.svelte';
  import type { SettingDef, SettingValue } from '../lib/client/bindings';
  import { messageOf, useApp } from '../shell/store.svelte';
  import { moduleRow, removeRow } from '../shell/setting-names';
  import { grow } from '../shell/grow';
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
  /** Text being edited. It wins over anything the engine answers until the field is left. */
  let edits = $state<Record<string, string>>({});
  const focused = new Set<string>();
  const valueOf = (def: SettingDef) => edits[def.key] ?? values?.[def.key] ?? def.control.default;

  // One save at a time, so an older answer never lands after a newer value.
  let saving: Promise<unknown> = Promise.resolve();
  function save(def: SettingDef, value: SettingValue) {
    saving = saving.then(async () => {
      const ok = await app.attempt(async () => {
        values = await app.client.call('module_setting_set', { id, key: def.key, value });
        await app.refresh();
      });
      if (!ok) return;
      saved.flash(def.label);
      if (!focused.has(def.key) && edits[def.key] === value) delete edits[def.key];
    });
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
    edits[def.key] = value;
    clearTimeout(timer);
    pending = () => save(def, value);
    timer = setTimeout(flush, PAUSE);
  }
  function left(def: SettingDef) {
    focused.delete(def.key);
    flush();
    void saving.then(() => {
      if (!focused.has(def.key) && edits[def.key] === values?.[def.key]) delete edits[def.key];
    });
  }
  onDestroy(flush);
</script>

{#if info}
  <div class="group">
    <Row name={moduleRow(info.name)} help={info.description}>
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
                <textarea class="field" rows="2" use:grow={String(valueOf(def))} aria-label={def.label} placeholder={control_.placeholder ?? ''} value={String(valueOf(def))} readonly={app.offline} onfocus={() => focused.add(def.key)} oninput={(e) => typed(def, e.currentTarget.value)} onblur={() => left(def)}></textarea>
              {:else}
                <input class="field" aria-label={def.label} placeholder={control_.placeholder ?? ''} value={String(valueOf(def))} readonly={app.offline} onfocus={() => focused.add(def.key)} oninput={(e) => typed(def, e.currentTarget.value)} onblur={() => left(def)} />
              {/if}
            {/snippet}
          </Row>
        {/each}
      </div>
    {/each}
  {/if}
  <div class="group">
    <Row name={removeRow(info.name)} help="Deletes what this module holds on the engine" quiet>
      {#snippet control()}
        <button type="button" class="btn danger" aria-label={removeRow(info.name)} disabled={app.offline} onclick={() => app.removeData(id)}>Remove</button>
      {/snippet}
    </Row>
  </div>
{/if}
