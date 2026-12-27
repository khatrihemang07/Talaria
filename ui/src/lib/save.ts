/**
 * Writing a file onto the device the interface is on, as its parts come: a browser's download, or
 * Android's own file writing. The Mac app's window drops downloads, so there the engine saves.
 */
export type Sink = {
  write(base64: string): void;
  /** Where the file now is, in words. */
  finish(): string;
  drop(): void;
};

/** How often Android is asked whether its save screen has been answered. */
const AGAIN = 500;
const bytes = (base64: string) => Uint8Array.from(atob(base64), (c) => c.charCodeAt(0));

export function downloadSink(name: string, type: string): Sink {
  const parts: Uint8Array<ArrayBuffer>[] = [];
  return {
    write: (base64) => parts.push(bytes(base64)),
    finish() {
      const url = URL.createObjectURL(new Blob(parts, { type }));
      const link = document.createElement('a');
      link.href = url;
      link.download = name;
      link.click();
      // Long after the download has taken it.
      setTimeout(() => URL.revokeObjectURL(url), 60_000);
      return `Saved to your downloads as ${name}.`;
    },
    drop: () => {},
  };
}

/** Android writes each part as it comes, so the file is never here whole. */
export async function androidSink(name: string, mime: string): Promise<Sink> {
  const bridge = window.TalariaAndroid;
  const handle = bridge?.saveStart?.(name, mime);
  if (!bridge?.saveState || !bridge.saveChunk || !bridge.saveEnd || !handle)
    throw new Error('This phone could not save the file.');
  let state = bridge.saveState(handle);
  // The save screen is the user's to take their time over.
  while (state === 'waiting') {
    await new Promise((resolve) => setTimeout(resolve, AGAIN));
    state = bridge.saveState(handle);
  }
  if (state === 'cancelled') throw new Error('Not saved.');
  if (state !== 'ready') throw new Error('The file could not be saved.');
  return {
    write(base64) {
      if (!bridge.saveChunk!(handle, base64)) throw new Error('The file could not be written.');
    },
    finish() {
      const where = bridge.saveEnd!(handle);
      if (!where) throw new Error('The file could not be written.');
      return where;
    },
    drop: () => bridge.saveCancel?.(handle),
  };
}
