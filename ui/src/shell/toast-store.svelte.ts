export type Toast = {
  id: number;
  message: string;
  undo: (() => void) | null;
  /** One more thing to do about what was said. */
  also?: { label: string; run: () => void } | undefined;
  /** Whether what Undo would take back is past taking back, as when it was undone elsewhere. */
  spent?: (() => Promise<boolean>) | undefined;
};

const LASTS = { plain: 4000, undoable: 8000 } as const;

/** One quiet message at a time; the newest replaces the last. */
export class Toasts {
  current = $state<Toast | null>(null);
  #timer: ReturnType<typeof setTimeout> | undefined;
  #next = 0;
  #lasts: number = LASTS.plain;

  /** Ask again whether the Undo on offer still does anything, and take the message away if not. */
  async review() {
    const toast = this.current;
    if (!toast?.spent) return;
    const spent = await toast.spent().catch(() => false);
    if (spent && this.current?.id === toast.id) this.dismiss();
  }

  show(message: string, undo?: () => void, lasts?: number, spent?: () => Promise<boolean>) {
    const id = ++this.#next;
    this.current = {
      id,
      message,
      spent,
      undo: undo
        ? () => {
            this.dismiss();
            undo();
          }
        : null,
    };
    this.#lasts = lasts ?? (undo ? LASTS.undoable : LASTS.plain);
    this.hold();
  }

  also(label: string, run: () => void) {
    if (!this.current) return;
    this.current = {
      ...this.current,
      also: {
        label,
        run: () => {
          this.dismiss();
          run();
        },
      },
    };
  }

  /** Keep it up while the pointer or focus is on it. */
  pause() {
    clearTimeout(this.#timer);
  }

  hold() {
    clearTimeout(this.#timer);
    this.#timer = setTimeout(() => this.dismiss(), this.#lasts);
  }

  dismiss() {
    clearTimeout(this.#timer);
    this.current = null;
  }
}
