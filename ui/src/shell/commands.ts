/** What the command menu can do from where the user is. */
import type { ItemRef } from '../lib/client/bindings';
import type { IconName } from '../lib/design/icons';
import { TEXT_SIZE_OPTIONS, type TextSize } from './fit';
import { LIGHTS } from './landscape';
import { keyOf } from './modal-controller.svelte';
import { screenHost } from './screen-host';
import type { Searchable } from './search';
import { SETTING } from './setting-names';
import { settingsIndex, touchOnly } from './settings-index';
import type { App } from './store.svelte';

export type Command = Searchable & {
  icon: IconName;
  /** Whose tile stands for it on a phone. */
  module?: string;
  key?: string;
  run?: () => void;
  step?: () => Step;
};
export type Step = { title: string; prompt: string; items: () => Command[] };

const cap = (t: string) => t.charAt(0).toUpperCase() + t.slice(1);

function itemCommands(app: App, ref: ItemRef): Command[] {
  const key = keyOf(ref);
  const view = app.modal.view(key);
  if (!view || ref.id.startsWith('new:')) return [];
  const sec = `For ${view.name}`;
  const out = (view.commands ?? []).map((c): Command => {
    const base = { sec, label: c.label, icon: c.icon, key: c.key };
    const { action, choices } = c;
    if (choices) {
      return {
        ...base,
        step: () => ({
          title: c.label,
          prompt: choices.prompt,
          items: () =>
            choices.options.map((o) => ({
              sec: c.label,
              label: o.label,
              hint: o.hint,
              icon: c.icon,
              run: () => void app.modal.run(o.action, key),
            })),
        }),
      };
    }
    return {
      ...base,
      run: () => {
        if (!action) return;
        if (!action.act) app.modal.open(ref, { main: true });
        void app.modal.run(action, key);
      },
    };
  });
  if (app.modal.key !== key) {
    out.push({ sec, label: 'Open', icon: 'chevron', key: '↵', run: () => app.modal.open(ref) });
  }
  return out;
}

function choice(
  title: string,
  options: [string, string][],
  current: string,
  set: (value: string) => void,
): () => Step {
  return () => ({
    title,
    prompt: 'Choose',
    items: () =>
      options.map(([value, label]) => ({
        sec: title,
        label,
        icon: 'sun',
        hint: current === value ? 'Current' : '',
        run: () => set(value),
      })),
  });
}

export function rootCommands(app: App, target: ItemRef | null): Command[] {
  const out: Command[] = target ? itemCommands(app, target) : [];
  const undo = app.toasts.current?.undo;
  if (undo) out.push({ sec: 'Edit', label: 'Undo', icon: 'back', key: 'Z', run: undo });
  app.places.forEach((p, i) => {
    out.push({
      sec: 'Go to',
      module: p === 'home' ? undefined : p,
      label: app.nameOf(p),
      icon: p === 'home' ? 'home' : (app.ui(p)?.icon ?? 'gear'),
      key: `⌘${i + 1}`,
      run: () => void app.go(p),
    });
  });
  for (const m of app.modules) {
    const ui = app.ui(m.id);
    if (!ui?.places || !app.isOn(m.id)) continue;
    for (const place of ui.places(app.moduleData(m.id))) {
      out.push({
        sec: 'Go to',
        module: m.id,
        label: place.label,
        hint: app.nameOf(m.id),
        icon: ui.icon,
        run: () => void app.go(m.id).then(() => place.go(screenHost(app, m.id))),
      });
    }
  }
  if (!app.noEngine && !app.outdated) {
    out.push({
      sec: 'Go to',
      label: 'Activity',
      icon: 'activity',
      run: () => void app.showActivity(),
    });
  }
  out.push({
    sec: 'Go to',
    label: 'Settings',
    icon: 'gear',
    key: '⌘,',
    run: () => app.openSettings(),
  });
  if (!app.noEngine && (app.device.role === 'engine' || app.isCompanion)) {
    out.push({
      sec: 'Devices',
      label: 'Add a device',
      // Also found by what someone would call it.
      hint: 'Pair or connect a phone, iPad or browser',
      icon: 'phone',
      run: () => {
        app.openSettings('devices');
        void app.devices.add();
      },
    });
  }
  for (const n of app.newItems) {
    out.push({
      sec: 'New',
      module: n.module,
      label: n.label,
      icon: 'plus',
      run: () => app.modal.open({ module: n.module, id: n.id }),
    });
  }
  const { settings } = app;
  const quick = app.themeSwitch;
  out.push({
    sec: 'Appearance',
    label: quick.label,
    icon: quick.icon,
    run: () => app.toggleTheme(),
  });
  out.push({
    sec: 'Appearance',
    label: 'Change theme',
    icon: 'sun',
    step: choice(
      'Theme',
      [
        ['system', 'System'],
        ['light', 'Light'],
        ['dark', 'Dark'],
      ],
      settings.theme,
      (v) => void app.set({ theme: v as typeof settings.theme }),
    ),
  });
  out.push({
    sec: 'Appearance',
    label: 'Change text size',
    icon: 'sun',
    step: choice(
      'Text size',
      TEXT_SIZE_OPTIONS.map((o) => [o.value, o.label]),
      app.textSize,
      (v) => void app.set({ textSize: v as TextSize }),
    ),
  });
  out.push({
    sec: 'Appearance',
    label: 'Change landscape light',
    icon: 'sun',
    step: choice(
      'Light',
      [['follow', 'Follow the time of day'], ...LIGHTS.map((l): [string, string] => [l, cap(l)])],
      settings.scene,
      (v) => void app.set({ scene: v as typeof settings.scene }),
    ),
  });
  if (app.mac && app.mode !== 'phone') {
    out.push({
      sec: 'Appearance',
      label: settings.sidebarCollapsed ? 'Expand sidebar' : 'Collapse sidebar',
      icon: 'side',
      key: '[',
      run: () => app.toggleSidebar(),
    });
  }
  if (app.figureIds.length) {
    out.push({
      sec: 'Appearance',
      label: settings.figuresCollapsed ? 'Show Home figures' : 'Hide Home figures',
      icon: 'panel',
      run: () => void app.setFiguresCollapsed(!settings.figuresCollapsed),
    });
  }
  if (!touchOnly(app)) {
    out.push({
      sec: 'Appearance',
      label: 'Keyboard shortcuts',
      icon: 'keys',
      key: '?',
      run: () => app.open({ kind: 'shortcuts' }),
    });
  }
  for (const m of app.modules) {
    const on = m.status.state !== 'off';
    out.push({
      sec: 'Modules',
      module: m.id,
      label: `Turn ${m.name} ${on ? 'off' : 'on'}`,
      icon: app.ui(m.id)?.icon ?? 'gear',
      run: () => void app.setEnabled(m.id, !on),
    });
  }
  for (const s of settingsIndex(app)) {
    // Already commands of their own, which go further than showing the row.
    if (s.name === SETTING.addDevice || s.name === SETTING.shortcuts) continue;
    out.push({
      sec: 'Settings',
      label: s.name,
      hint: s.paneName,
      icon: 'gear',
      later: true,
      run: () => app.openSettings(s.pane, s.name),
    });
  }
  for (const m of app.modules) {
    const ui = app.ui(m.id);
    if (!ui || !app.isOn(m.id)) continue;
    for (const e of ui.entries(app.moduleData(m.id))) {
      out.push({
        sec: e.section,
        module: m.id,
        label: e.label,
        hint: e.hint,
        icon: ui.icon,
        later: true,
        content: e.search !== false,
        run: () => app.modal.open({ module: m.id, id: e.id }),
      });
    }
  }
  return out;
}

/** A phone's list before anything is typed: what is waiting, then New, then the rest. */
export function phoneOrder(app: App, all: Command[]): Command[] {
  const waiting = (app.home?.waiting ?? []).map(
    (w): Command => ({
      sec: 'Waiting for you',
      module: w.item.module,
      label: w.title,
      hint: w.subtitle,
      icon: app.ui(w.item.module)?.icon ?? 'gear',
      run: () => app.modal.open(w.item, { list: 'wait' }),
    }),
  );
  const made = all.filter((c) => c.sec === 'New');
  return [...waiting, ...made, ...all.filter((c) => c.sec !== 'New')];
}
