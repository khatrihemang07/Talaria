/**
 * Saving a file on a device that is not the engine: the engine fetches it, it comes over in parts,
 * and the device writes it. A save goes on whatever is shown meanwhile.
 */
import { SvelteMap } from 'svelte/reactivity';
import type { BodyHost } from '../../lib/modules/types';
import { androidSink, downloadSink, type Sink } from '../../lib/save';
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
    // A browser's download says only that it is a file, so nothing opens it.
    sink = android
      ? await androidSink(file.name, file.mime)
      : downloadSink(file.name, 'application/octet-stream');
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
