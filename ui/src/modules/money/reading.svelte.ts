/** One thing asked for while it is on screen, and asked again when anything changes. */
export function reading<T>(
  key: () => string | null,
  changed: () => unknown,
  ask: (key: string) => Promise<unknown>,
) {
  const state = $state<{ value?: T; of?: string; failed: boolean }>({ failed: false });
  $effect(() => {
    const wanted = key();
    changed();
    if (wanted === null) return;
    let live = true;
    ask(wanted).then(
      (value) => {
        if (!live) return;
        state.value = value as T;
        state.of = wanted;
        state.failed = false;
      },
      () => {
        if (live) state.failed = true;
      },
    );
    return () => {
      live = false;
    };
  });
  return {
    /** The answer for what is wanted now, else nothing. */
    get value(): T | undefined {
      return state.of === key() ? state.value : undefined;
    },
    get failed() {
      return state.failed && state.of !== key();
    },
  };
}
