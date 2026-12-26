/** A change made from the settings: said when done, with Undo where the engine offers it. */
import { tick } from 'svelte';
import { type App, messageOf } from '../../shell/store.svelte';

/**
 * A button is off while its change is under way, and may be gone once it is made. Either drops
 * the focus out of Settings: it goes back to the button, or to Settings itself.
 */
function keepFocus(from: HTMLElement | null) {
  if (document.activeElement !== document.body) return;
  const usable = from?.isConnected && !from.matches(':disabled') && from !== document.body;
  const to = usable ? from : document.querySelector<HTMLElement>('[role="dialog"].settings');
  to?.focus({ preventScroll: true });
}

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
      const from = document.activeElement as HTMLElement | null;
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
      await tick();
      keepFocus(from);
      return ok;
    },
  };
}
export type Changer = ReturnType<typeof changer>;
