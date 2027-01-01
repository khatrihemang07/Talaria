/** What a module's own screen, header buttons, bar and panels are given. */
import type { PanelSpec, ScreenHost } from '../lib/modules/types';
import { keyOf } from './modal-controller.svelte';
import { modulePane } from './settings-index';
import type { App } from './store.svelte';

export function screenHost(app: App, module: string): ScreenHost {
  const key = (id: string) => keyOf({ module, id });
  return {
    data: <T>() => app.moduleData(module) as T,
    get phone() {
      return app.mode === 'phone';
    },
    get off() {
      return app.offline || app.locked(module);
    },
    get offReason() {
      if (app.locked(module)) {
        const mac = app.updateLine('').includes('your Mac');
        return `Update Talaria on ${mac ? 'your Mac' : `this ${app.noun}`} to change this.`;
      }
      return app.explains ? app.offlineReason : '';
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
    act: async (name, input, undone, offered) => {
      const done = await app.change(module, name, input, undone, offered);
      if (done && app.ui(module)?.show) app.modal.lastDone = Date.now();
      return done;
    },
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
    notify: (message) => app.toasts.show(message),
    offer: (label, run) => app.toasts.also(label, run),
    get covered() {
      return app.layers.length > 0;
    },
    get guarded() {
      return app.modal.guarded;
    },
    // Only a panel steps back within itself; a screen says `wayBack`.
    backStep: () => {},
    want: (id, around = []) => {
      // An open dialog reads for itself; once it has gone the screen reads again.
      if (!app.modal.queue) app.reads.want(key(id), around.map(key));
    },
    item: (id, left) => {
      const of = key(id);
      return {
        get read() {
          return app.reads.get(of) ?? { state: 'loading' as const };
        },
        get view() {
          return app.modal.view(of);
        },
        host: app.modal.host(() => of, left),
        run: (action) => void app.modal.run(action, of, undefined, left),
      };
    },
  };
}
