/** What a module's own screen, header buttons, bar and panels are given. */
import type { PanelSpec, ScreenHost } from '../lib/modules/types';
import { modulePane } from './settings-index';
import type { App } from './store.svelte';

export function screenHost(app: App, module: string): ScreenHost {
  return {
    data: <T>() => app.moduleData(module) as T,
    get phone() {
      return app.mode === 'phone';
    },
    get off() {
      return app.offline || app.locked(module);
    },
    get onEngine() {
      return app.device.role === 'engine';
    },
    get now() {
      return app.now;
    },
    view: <T>() => app.views[module] as T | undefined,
    setView: (patch, options) => app.setView(module, patch, options?.keepPages),
    draft: (key) => app.drafts.get(key),
    setDraft: (key, value) => app.drafts.set(key, value),
    showMore: () => void app.showMore(module),
    open: (id, options) => app.modal.open({ module, id }, options),
    openPage: (id) => void app.openPage({ module, id }),
    back: () => void app.leavePage(),
    wayBack: (run) => app.wayBack(module, run),
    act: (name, input) => app.change(module, name, input),
    query: (name, input) => app.readQuery(module, name, input),
    panel: (spec: PanelSpec, anchor) => {
      // One at a time: a panel asked for from a panel or an item takes its place.
      app.close(app.find('panel'));
      if (spec.kind !== 'menu') app.close(app.find('item'));
      app.open({
        kind: 'panel',
        module,
        spec,
        anchor: anchor?.getBoundingClientRect() ?? null,
      });
    },
    openSettings: (subpage) => app.openSettings(modulePane(module, subpage)),
    confirm: (title, text, yes, run) => app.confirm(title, text, yes, run),
  };
}
