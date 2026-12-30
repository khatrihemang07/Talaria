<script lang="ts">
  import { onDestroy, untrack } from 'svelte';
  import Segmented from '../lib/design/Segmented.svelte';
  import Switch from '../lib/design/Switch.svelte';
  import type { SettingDef, SettingValue } from '../lib/client/bindings';
  import { ApiError } from '../lib/client/client';
  import { messageOf, useApp } from '../shell/store.svelte';
  import { moduleRow, SETTING } from '../shell/setting-names';
  import { grow } from '../shell/grow';
  import { blocked, needsAi, prerequisiteLine } from './modules';
  import Row from './Row.svelte';
  import { useSaved } from './saved.svelte';

  let { id, subpage = null }: { id: string; subpage?: string | null } = $props();
  const app = useApp();
  const saved = useSaved();

  const info = $derived(app.info(id));
  const off = $derived(app.offline || app.locked(id));
  const on = $derived(!!info && info.status.state !== 'off');
  let values = $state.raw<Record<string, SettingValue> | null>(
    untrack(() => app.knownSettings[id] ?? null),
  );
  /** What the engine refused, by setting. */
  let errors = $state<Record<string, string>>({});
  let alive = true;
  let page = $state<HTMLElement>();
  let failed = $state('');

  $effect(() => {
    if (!on || subpage) return;
    untrack(async () => {
      try {
        values = await app.client.call('module_settings_get', { id });
        app.knownSettings[id] = values;
        failed = '';
      } catch (error) {
        app.noteFailure(error);
        if (!app.offline) failed = messageOf(error);
      }
    });
  });

  /** Why the module a setting reaches could not give now. */
  const unreachable = (def: SettingDef) =>
    info?.links.find((l) => l.setting === def.key)?.unavailable ?? null;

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

  /** Say it at the field and stay there. Once the page has gone, the toast says it. */
  function refused(def: SettingDef, error: unknown): boolean {
    if (!alive || !(error instanceof ApiError) || error.code !== 'validation') return false;
    errors[def.key] = error.message;
    page?.querySelector<HTMLElement>(`[data-setting="${def.key}"]`)?.focus();
    return true;
  }

  // One save at a time, so an older answer never lands after a newer value.
  let saving: Promise<unknown> = Promise.resolve();
  function save(def: SettingDef, value: SettingValue) {
    saving = saving.then(async () => {
      const ok = await app.attempt(async () => {
        values = await app.client.call('module_setting_set', { id, key: def.key, value });
          app.knownSettings[id] = values;
          await app.refresh();
        },
        (error) => refused(def, error),
      );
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
    delete errors[def.key];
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
  onDestroy(() => {
    alive = false;
    flush();
  });
</script>

<!-- The settings the engine describes, by group. -->
{#snippet rest(elsewhere: string[] = [])}
  {#if info && on && (values || app.offline)}
    {#each groups as [group, all] (group)}
      {@const defs = all.filter((d) => !elsewhere.includes(d.key))}
      <div class="group" hidden={!defs.length}>
        {#if group}<h3>{group}</h3>{/if}
        {#each defs as def (def.key)}
          {@const control_ = def.control}
          {@const example = app.ui(id)?.settingExample?.(def.key, (k) => String(valueOf(info.settings.find((d) => d.key === k) ?? def)))}
          {@const why = unreachable(def)}
          <Row name={def.label} help={why ? [def.help, why].filter(Boolean).join(' ') : def.help} column={control_.type === 'text' || !!example}>
            {#snippet control()}
              {#if control_.type === 'toggle'}
                <!-- What is on can always be turned off. -->
                <Switch label={def.label} checked={valueOf(def) === true} disabled={off || (!!why && valueOf(def) !== true)} onchange={(v) => save(def, v)} />
              {:else if control_.type === 'choice' && control_.options.length <= 3}
                <Segmented label={def.label} options={control_.options} value={String(valueOf(def))} disabled={off} onchange={(v) => save(def, v)} />
              {:else if control_.type === 'choice'}
                <select class="field" aria-label={def.label} value={valueOf(def)} disabled={off} onchange={(e) => save(def, e.currentTarget.value)}>
                  {#each control_.options as o (o.value)}<option value={o.value}>{o.label}</option>{/each}
                </select>
              {:else if control_.multiline}
                <textarea class="field" data-setting={def.key} aria-invalid={errors[def.key] ? true : undefined} rows="2" use:grow={String(valueOf(def))} aria-label={def.label} placeholder={control_.placeholder ?? ''} value={String(valueOf(def))} readonly={off} onfocus={() => focused.add(def.key)} oninput={(e) => typed(def, e.currentTarget.value)} onblur={() => left(def)}></textarea>
              {:else}
                <input class="field" autocomplete="off" enterkeyhint="done" data-setting={def.key} aria-invalid={errors[def.key] ? true : undefined} onkeydown={(e) => e.key === 'Enter' && flush()} aria-label={def.label} placeholder={control_.placeholder ?? ''} value={String(valueOf(def))} readonly={off} onfocus={() => focused.add(def.key)} oninput={(e) => typed(def, e.currentTarget.value)} onblur={() => left(def)} />
              {/if}
              {#if errors[def.key]}<div class="err" role="alert">{errors[def.key]}</div>{/if}
              {#if example}<div class="example">{example}</div>{/if}
            {/snippet}
          </Row>
        {/each}
      </div>
    {/each}
  {/if}
{/snippet}

{#if info}
<div class="pagebody" bind:this={page}>
  {#if app.explains}<p class="sub" role="status">{app.offlineReason}</p>{:else if !app.offline && off}<p class="sub" role="status">{app.updateLine(app.nameOf(id))}</p>{/if}
  {#if !subpage}
    <div class="group">
      <Row name={moduleRow(info.name)} help={info.description}>
        {#snippet control()}
          <Switch label="{info.name} module" checked={on} disabled={blocked(info) || app.offline} onchange={(v) => app.setEnabled(id, v)} />
        {/snippet}
      </Row>
      {#if info.prerequisites.length}<p class="sub">{prerequisiteLine(info)}</p>{/if}
      {#if needsAi(info)}<div class="need"><button type="button" class="btn" onclick={() => app.openSettings('ai', SETTING.addConnection)}>Set up AI</button></div>{/if}
      {#if info.status.state === 'failed'}<p class="err" role="alert">{info.status.reason}</p>{/if}
    </div>
  {/if}
  {#if on && failed}<p class="err" role="alert">{failed}</p>{/if}
  {#if on && app.ui(id)?.settings}
    {@const Own = app.ui(id)!.settings!}
    <Own {subpage} {rest} />
  {:else}
    {@render rest()}
  {/if}
</div>
{/if}
