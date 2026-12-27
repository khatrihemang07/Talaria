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

/** A pane is a page, or one of its subpages: `ai`, `module:apply`, `module:apply/limits`. */
export function parsePane(pane: string): { page: string; sub: string | null } {
  const [page = '', sub = null] = pane.split('/');
  return { page, sub };
}

export const modulePane = (id: string, subpage?: string) =>
  `module:${id}${subpage ? `/${subpage}` : ''}`;

const pageName = (app: App, page: string) =>
  page.startsWith('module:')
    ? app.nameOf(page.slice('module:'.length))
    : (corePanes(app).find((p) => p.id === page)?.name ?? 'Settings');

/** Nothing when the page has no such subpage here and now. */
function subpageName(app: App, page: string, sub: string): string | undefined {
  if (page === 'general')
    return sub === 'shortcuts' && !touchOnly(app) ? SETTING.shortcuts : undefined;
  if (page === 'ai') return sub === 'usage' ? SETTING.usage : undefined;
  const id = page.slice('module:'.length);
  return app.info(id)?.status.state === 'off' ? undefined : app.ui(id)?.subpages?.[sub];
}

/**
 * The pane to show when one is asked for. A page or subpage this device does not have falls back to
 * what it does; empty is a phone's list.
 */
export function resolvePane(app: App, asked: string): string {
  const first = corePanes(app)[0]!.id;
  if (!asked) return app.mode === 'phone' ? '' : first;
  const { page, sub } = parsePane(asked);
  if (!page.startsWith('module:') && !corePanes(app).some((p) => p.id === page)) return first;
  return sub && subpageName(app, page, sub) ? asked : page;
}

export function paneName(app: App, pane: string): string {
  const { page, sub } = parsePane(pane);
  return (sub && subpageName(app, page, sub)) || pageName(app, page);
}

export function settingsIndex(app: App): { pane: string; name: string; paneName: string }[] {
  const paired = app.device.role === 'engine' || app.isCompanion;
  const NAMES: Record<string, string[]> = {
    general: [...(macOptions(app) ? [SETTING.menuBar, SETTING.login] : []), SETTING.version],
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
    ],
    devices: paired ? [SETTING.engine, SETTING.addDevice, SETTING.browser] : [SETTING.yourMac],
    data: [SETTING.dataFolder, ...app.modules.map((m) => removeRow(m.name))],
  };
  const SUBPAGES: Record<string, [sub: string, name: string][]> = {
    general: touchOnly(app) ? [] : [['shortcuts', SETTING.shortcuts]],
    ai: [['usage', SETTING.usage]],
  };
  const core = corePanes(app).flatMap((p) => [
    ...(NAMES[p.id] ?? []).map((name) => [p.id, name] as const),
    ...(SUBPAGES[p.id] ?? []).map(([sub, name]) => [`${p.id}/${sub}`, name] as const),
  ]);
  const modules = app.noEngine
    ? []
    : app.modules.flatMap((m) => {
        // A module that is off shows only its switch.
        const on = m.status.state !== 'off';
        const rows: { name: string; subpage?: string }[] = [
          { name: moduleRow(m.name) },
          ...(on ? (app.ui(m.id)?.settingsRows ?? []) : []),
        ];
        // A setting the module draws on a page of its own is already there, under its name.
        const drawn = new Set(rows.map((r) => r.name));
        if (on)
          rows.push(
            ...m.settings.filter((s) => !drawn.has(s.label)).map((s) => ({ name: s.label })),
          );
        return rows.map(({ name, subpage }) => [modulePane(m.id, subpage), name] as const);
      });
  return [...core, ...modules].map(([pane, name]) => ({
    pane,
    name,
    // The page's name, also for what is on one of its subpages.
    paneName: pageName(app, parsePane(pane).page),
  }));
}
