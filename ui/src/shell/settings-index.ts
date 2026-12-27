/** The settings pages, and every setting by name so it can be searched for. */
import { moduleRow, removeRow, SETTING } from './setting-names';
import type { App } from './store.svelte';

export type Pane = { id: string; name: string };

export function corePanes(app: App): Pane[] {
  const touch = app.mode === 'phone' || app.device.platform === 'android';
  const full = !app.noEngine;
  // The Mac's own options: in its own window, and on whatever is connected to it.
  const general = (app.host && app.mac) || (app.isCompanion && full);
  return [
    ...(general ? [{ id: 'general', name: 'General' }] : []),
    { id: 'appearance', name: 'Appearance' },
    ...(full
      ? [
          { id: 'engine', name: 'Engine' },
          { id: 'ai', name: 'AI' },
          { id: 'devices', name: 'Devices' },
          { id: 'privacy', name: 'Privacy and data' },
        ]
      : [{ id: 'devices', name: 'Devices' }]),
    ...(touch ? [] : [{ id: 'shortcuts', name: 'Shortcuts' }]),
    { id: 'about', name: 'About' },
  ];
}

export function paneName(app: App, pane: string): string {
  if (pane === 'modules') return 'Modules';
  if (pane.startsWith('module:')) return app.nameOf(pane.slice('module:'.length));
  return corePanes(app).find((p) => p.id === pane)?.name ?? 'Settings';
}

export function settingsIndex(app: App): { pane: string; name: string; paneName: string }[] {
  const NAMES: Record<string, string[]> = {
    general: [SETTING.menuBar, SETTING.login],
    appearance: [
      SETTING.theme,
      SETTING.textSize,
      SETTING.light,
      ...(app.figureIds.length ? [SETTING.figures] : []),
    ],
    engine: [SETTING.engine, SETTING.version, SETTING.dataFolder],
    ai: [
      SETTING.connections,
      SETTING.addConnection,
      ...(app.modules.length ? [SETTING.moduleAi] : []),
      SETTING.usage,
    ],
    devices:
      app.device.role === 'engine' || app.isCompanion
        ? [SETTING.addDevice, SETTING.browser]
        : [SETTING.yourMac],
    privacy: [SETTING.dataFolder],
    about: [SETTING.version],
  };
  const core = corePanes(app).flatMap((p) =>
    (NAMES[p.id] ?? []).map((name) => [p.id, name] as const),
  );
  const modules = app.noEngine
    ? []
    : [
        ['modules', 'Modules'] as const,
        ...app.modules.flatMap((m) => [
          [`module:${m.id}`, moduleRow(m.name)] as const,
          ...(m.status.state === 'off' ? [] : (app.ui(m.id)?.settingsRows ?? [])).map(
            (name) => [`module:${m.id}`, name] as const,
          ),
          // A module that is off shows only its switch and its data.
          ...(m.status.state === 'off' ? [] : m.settings).map(
            (s) => [`module:${m.id}`, s.label] as const,
          ),
          [`module:${m.id}`, removeRow(m.name)] as const,
        ]),
      ];
  return [...core, ...modules].map(([pane, name]) => ({
    pane,
    name,
    paneName: paneName(app, pane),
  }));
}
