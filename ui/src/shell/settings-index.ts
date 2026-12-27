/** The settings pages, and every setting by name so it can be searched for. */
import { moduleRow, removeRow, SETTING } from './setting-names';
import type { App } from './store.svelte';

export type Pane = { id: string; name: string };

/** A phone has no keyboard to speak of, whatever the engine is. */
export const touchOnly = (app: App) => app.mode === 'phone' || app.device.platform === 'android';

/** The Mac's own options: in its own window, and on whatever is connected to it. */
export const macOptions = (app: App) => (app.host && app.mac) || (app.isCompanion && !app.noEngine);

export function corePanes(app: App): Pane[] {
  const full = !app.noEngine;
  return [
    { id: 'general', name: 'General' },
    { id: 'appearance', name: 'Appearance' },
    ...(full ? [{ id: 'ai', name: 'AI' }] : []),
    { id: 'devices', name: 'Devices' },
    ...(full ? [{ id: 'data', name: 'Data' }] : []),
  ];
}

export function paneName(app: App, pane: string): string {
  if (pane.startsWith('module:')) return app.nameOf(pane.slice('module:'.length));
  return corePanes(app).find((p) => p.id === pane)?.name ?? 'Settings';
}

export function settingsIndex(app: App): { pane: string; name: string; paneName: string }[] {
  const paired = app.device.role === 'engine' || app.isCompanion;
  const NAMES: Record<string, string[]> = {
    general: [
      ...(macOptions(app) ? [SETTING.menuBar, SETTING.login] : []),
      SETTING.version,
      ...(touchOnly(app) ? [] : [SETTING.shortcuts]),
    ],
    appearance: [
      SETTING.theme,
      SETTING.textSize,
      SETTING.light,
      ...(app.figureIds.length ? [SETTING.figures] : []),
    ],
    ai: [
      SETTING.connections,
      SETTING.addConnection,
      ...(app.modules.length ? [SETTING.moduleAi] : []),
      SETTING.usage,
    ],
    devices: paired ? [SETTING.engine, SETTING.addDevice, SETTING.browser] : [SETTING.yourMac],
    data: [SETTING.dataFolder, ...app.modules.map((m) => removeRow(m.name))],
  };
  const core = corePanes(app).flatMap((p) =>
    (NAMES[p.id] ?? []).map((name) => [p.id, name] as const),
  );
  const modules = app.noEngine
    ? []
    : app.modules.flatMap((m) => {
        // A module that is off shows only its switch.
        const on = m.status.state !== 'off';
        const names = [
          moduleRow(m.name),
          ...(on ? (app.ui(m.id)?.settingsRows ?? []) : []),
          ...(on ? m.settings.map((s) => s.label) : []),
        ];
        return names.map((name) => [`module:${m.id}`, name] as const);
      });
  return [...core, ...modules].map(([pane, name]) => ({
    pane,
    name,
    paneName: paneName(app, pane),
  }));
}
