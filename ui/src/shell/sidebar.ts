export const SIDEBAR = { min: 200, max: 340, snap: 150, rail: 64, initial: 232, step: 16 } as const;

export type SidebarState = { width: number; collapsed: boolean };

const clamp = (w: number) => Math.round(Math.max(SIDEBAR.min, Math.min(SIDEBAR.max, w)));

/** The width on screen. A touch iPad starts narrower until the user chooses a width. */
export function sidebarWidth(state: SidebarState, tablet: boolean): number {
  if (state.collapsed) return SIDEBAR.rail;
  if (tablet && state.width === SIDEBAR.initial) return SIDEBAR.min;
  return clamp(state.width || SIDEBAR.initial);
}

/** Dragging to `x`: below the snap point the sidebar becomes a rail and remembers its width. */
export function dragSidebar(state: SidebarState, x: number): SidebarState {
  if (x < SIDEBAR.snap) return { width: state.width, collapsed: true };
  return { width: clamp(x), collapsed: false };
}

export function keySidebar(state: SidebarState, key: string, tablet: boolean): SidebarState | null {
  const w = sidebarWidth(state, tablet);
  switch (key) {
    case 'ArrowLeft':
      return dragSidebar(state, state.collapsed || w <= SIDEBAR.min ? 0 : clamp(w - SIDEBAR.step));
    case 'ArrowRight':
      return dragSidebar(state, state.collapsed ? SIDEBAR.min : w + SIDEBAR.step);
    case 'Home':
      return dragSidebar(state, 0);
    case 'End':
      return dragSidebar(state, SIDEBAR.max);
    case 'Enter':
      return { width: state.width, collapsed: !state.collapsed };
    default:
      return null;
  }
}
