/**
 * Saving a file on a device that is not the engine: the engine fetches it, it comes over in parts,
 * and the device writes it. A save goes on whatever is shown meanwhile.
 */
import { SvelteMap } from 'svelte/reactivity';
import type { BodyHost } from '../../lib/modules/types';
import { acts, type Conversation } from './adapter';
import type { MailFile, MailFilePart } from './types';

export type Saving =
  | { state: 'busy' }
  | { state: 'done'; where: string }
  | { state: 'failed'; reason: string };

/** How often, and how long, to ask whether the engine has the file. */
const AGAIN = 500;
const PATIENCE = 240;

const held = new SvelteMap<string, Saving>();
const keyOf = (message: string, file: string) => `${message}/${file}`;
export const savingOf = (message: string, file: string) => held.get(keyOf(message, file));
export const forgetSaving = () => held.clear();

const wait = () => new Promise((r) => setTimeout(r, AGAIN));
const bytes = (base64: string) => Uint8Array.from(atob(base64), (c) => c.charCodeAt(0));

type Sink = {
  write(base64: string): void;
  /** Where the file now is, in words. */
  finish(): string;
  drop(): void;
};

/** A browser's download. Its type says only that it is a file, so nothing opens it. */
function download(name: string): Sink {
  const parts: Uint8Array<ArrayBuffer>[] = [];
  return {
    write: (base64) => parts.push(bytes(base64)),
    finish() {
      const url = URL.createObjectURL(new Blob(parts, { type: 'application/octet-stream' }));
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
async function phone(file: MailFile): Promise<Sink> {
  const bridge = window.TalariaAndroid;
  const handle = bridge?.saveStart?.(file.name, file.mime);
  if (!bridge?.saveState || !bridge.saveChunk || !bridge.saveEnd || !handle)
    throw new Error('This phone could not save the file.');
  let state = bridge.saveState(handle);
  // The save screen is the user's to take their time over.
  while (state === 'waiting') {
    await wait();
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

export async function saveFile(
  host: BodyHost,
  conversation: string,
  message: string,
  file: MailFile,
): Promise<void> {
  const key = keyOf(message, file.id);
  if (held.get(key)?.state === 'busy') return;
  held.set(key, { state: 'busy' });
  const { query, act } = host.module();
  const android = host.android;
  let sink: Sink | null = null;
  try {
    const get = acts.fileGet(message, file.id);
    await act(get.name, get.input);
    for (let asked = 0; ; asked++) {
      const now = (await query('conversation', { id: conversation })) as Conversation;
      const state = now.messages
        .find((m) => m.id === message)
        ?.files.find((f) => f.id === file.id)?.state;
      if (state?.state === 'here' || state?.state === 'saved') break;
      if (state?.state === 'failed') throw new Error(state.reason);
      if (!state || asked >= PATIENCE) throw new Error('The file did not arrive. Try again.');
      await wait();
    }
    sink = android ? await phone(file) : download(file.name);
    for (let offset: number | null = 0; offset !== null; ) {
      const part = (await query('file_part', {
        message,
        file: file.id,
        offset,
      })) as MailFilePart;
      sink.write(part.data);
      offset = part.next;
    }
    held.set(key, { state: 'done', where: sink.finish() });
  } catch (error) {
    sink?.drop();
    held.set(key, {
      state: 'failed',
      reason: error instanceof Error ? error.message : 'The file could not be saved.',
    });
  }
}
