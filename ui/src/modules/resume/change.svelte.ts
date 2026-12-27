/** A change made from inside an item or the settings: said when done, with Undo where offered. */
import { tick } from 'svelte';
import { type App, messageOf } from '../../shell/store.svelte';

/**
 * A button is off while its change is under way, and may be gone once it is made. Either drops
 * the focus out of the dialog: it goes back to the button, or to the dialog itself.
 */
function keepFocus(from: HTMLElement | null, dialog: Element | null | undefined) {
  if (document.activeElement !== document.body) return;
  const usable = from?.isConnected && !from.matches(':disabled') && from !== document.body;
  const to = usable ? from : (dialog as HTMLElement | null | undefined);
  if (to?.isConnected) to.focus({ preventScroll: true });
}

export function changer(app: App) {
  const state = $state({ refused: '', working: false });
  return {
    get refused() {
      return state.refused;
    },
    get off() {
      return app.offline || app.locked('resume') || state.working;
    },
    async run(change: { name: string; input: unknown }): Promise<boolean> {
      if (state.working) return false;
      const from = document.activeElement as HTMLElement | null;
      const dialog = from?.closest('[role="dialog"]');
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
      keepFocus(from, dialog);
      return ok;
    },
  };
}
export type Changer = ReturnType<typeof changer>;
