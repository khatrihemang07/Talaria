/** The settings pages, and every setting by name so it can be searched for. */
import type { App } from './store.svelte';

export type Pane = { id: string; name: string };

export function corePanes(app: App): Pane[] {
  const touch = app.engine?.platform === 'android';
  const full = !app.noEngine;
  return [
    ...(app.host && app.mac ? [{ id: 'general', name: 'General' }] : []),
    { id: 'appearance', name: 'Appearance' },
    ...(full
      ? [
          { id: 'engine', name: 'Engine' },
          { id: 'privacy', name: 'Privacy and data' },
        ]
      : []),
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
    general: ['Menu bar icon', 'Open at login'],
    appearance: ['Theme', 'Landscape light', ...(app.figureIds.length ? ['Home figures'] : [])],
    engine: ['Engine', 'Version', 'Data folder'],
    privacy: ['Data folder', 'Remove module data'],
    about: ['Version'],
  };
  const core = corePanes(app).flatMap((p) =>
    (NAMES[p.id] ?? []).map((name) => [p.id, name] as const),
  );
  const modules = app.noEngine
    ? []
    : [
        ['modules', 'Modules'] as const,
        ...app.modules.flatMap((m) => [
          [`module:${m.id}`, `${m.name} module`] as const,
          ...m.settings.map((s) => [`module:${m.id}`, s.label] as const),
        ]),
      ];
  return [...core, ...modules].map(([pane, name]) => ({
    pane,
    name,
    paneName: paneName(app, pane),
  }));
}
