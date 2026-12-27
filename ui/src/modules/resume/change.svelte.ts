/** A change made from inside an item or the settings: said when done, with Undo where offered. */
import { tick } from 'svelte';
import { type App, messageOf } from '../../shell/store.svelte';
import { keepNear } from './focus';

export function changer(app: App) {
  const state = $state({ refused: '', working: false });
  return {
    get refused() {
      return state.refused;
    },
    get off() {
      return app.offline || app.locked('resume') || state.working;
    },
    /** `then` is where the focus goes if what was pressed goes with the change. */
    async run(
      change: { name: string; input: unknown },
      then?: () => HTMLElement | null | undefined,
    ): Promise<boolean> {
      if (state.working) return false;
      // Taken before the button is turned off, which may drop the focus.
      const settle = keepNear(document.activeElement as HTMLElement | null, then);
      state.refused = '';
      state.working = true;
      const ok = await app.attempt(
        async () => {
          const outcome = await app.client.call('module_act', { module: 'resume', ...change });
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
      await tick();
      settle?.();
      return ok;
    },
  };
}
export type Changer = ReturnType<typeof changer>;
