import type { CoreSettings } from './bindings';

/** The settings before any have been read, as a new install has them. */
export const DEFAULT_SETTINGS: CoreSettings = {
  theme: 'system',
  textSize: 'standard',
  scene: 'follow',
  sidebarWidth: 232,
  sidebarCollapsed: false,
  figuresCollapsed: false,
  figuresOrder: [],
  figuresHidden: [],
  menuBarIcon: false,
  openAtLogin: false,
};
