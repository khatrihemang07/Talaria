import type { App } from './store.svelte';

export function newMenu(app: App, anchor: Element | null) {
  if (app.offline) return app.toasts.show(app.offlineReason);
  app.open({
    kind: 'menu',
    label: 'New',
    anchor: anchor?.getBoundingClientRect() ?? null,
    rows: app.newItems.map((n) => ({
      label: n.label,
      icon: app.ui(n.module)?.icon ?? 'plus',
      run: () => app.modal.open({ module: n.module, id: n.id }),
    })),
  });
}
