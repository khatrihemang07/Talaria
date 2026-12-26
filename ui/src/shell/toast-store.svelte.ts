export type Toast = { id: number; message: string; undo: (() => void) | null };

const LASTS = { plain: 4000, undoable: 8000 } as const;

/** One quiet message at a time; the newest replaces the last. */
export class Toasts {
  current = $state<Toast | null>(null);
  #timer: ReturnType<typeof setTimeout> | undefined;
  #next = 0;

  show(message: string, undo?: () => void) {
    const id = ++this.#next;
    this.current = {
      id,
      message,
      undo: undo
        ? () => {
            this.dismiss();
            undo();
          }
        : null,
    };
    this.hold(undo ? LASTS.undoable : LASTS.plain);
  }

  /** Keep it up while the pointer or focus is on it. */
  pause() {
    clearTimeout(this.#timer);
  }

  hold(ms: number = LASTS.plain) {
    clearTimeout(this.#timer);
    this.#timer = setTimeout(() => this.dismiss(), ms);
  }

  dismiss() {
    clearTimeout(this.#timer);
    this.current = null;
  }
}
