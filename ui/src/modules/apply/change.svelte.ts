/** A change made from the settings: said when done, with Undo where the engine offers it. */
import { type App, messageOf } from '../../shell/store.svelte';

export function changer(app: App) {
  const state = $state({ refused: '', working: false });
  return {
    get refused() {
      return state.refused;
    },
    get off() {
      return app.offline || app.locked('apply') || state.working;
    },
    async run(change: { name: string; input: unknown }): Promise<boolean> {
      state.refused = '';
      state.working = true;
      const ok = await app.attempt(
        async () => {
          const outcome = await app.client.call('module_act', { module: 'apply', ...change });
          await app.refresh();
          const { undo, message } = outcome;
          if (message) app.toasts.show(message, undo ? () => void app.undoToken(undo) : undefined);
        },
        (error) => {
          state.refused = messageOf(error);
          return true;
        },
      );
      state.working = false;
      return ok;
    },
  };
}
export type Changer = ReturnType<typeof changer>;
