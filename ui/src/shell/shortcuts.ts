/** The shortcuts that do something here: the shell's own, and those of the modules that are on. */
import type { App } from './store.svelte';

export type Shortcut = [what: string, keys: string];

export function shortcuts(app: App): Shortcut[] {
  const on = app.modules.flatMap((m) => (app.isOn(m.id) ? (app.ui(m.id) ?? []) : []));
  // Some shortcuts act on items, which only modules have.
  const items = (list: Shortcut[]) => (on.length ? list : []);
  return [
    ['Command menu', '⌘K or /'],
    on.length ? ['Home and modules', '⌘1 to ⌘9'] : ['Home', '⌘1'],
    ['Settings', '⌘,'],
    ...items([
      ['Move in a list or between items', '↑ ↓ or J K'],
      ['Open the item', 'Return'],
      ['Main action', 'Return or ⌘Return'],
    ]),
    ...on.flatMap((ui) => ui.shortcuts ?? []),
    ['Close or go back', 'Esc'],
    ...items([['Undo', 'Z']]),
    ...(app.newItems.length ? [['New', 'N'] as Shortcut] : []),
    ...(app.mac ? [['Show or narrow the sidebar', '['] as Shortcut] : []),
    ['Show shortcuts', '?'],
  ];
}
