/** Files on their way to the Mac, kept while the user is elsewhere. */
import type { App } from '../../shell/store.svelte';
import { messageOf } from '../../shell/store.svelte';
import { act } from './adapter';

/** 700,000 characters of base64, which is this many bytes. */
export const PART = 525_000;
const LARGEST = 20 * 1024 * 1024;
const KINDS = /\.(pdf|xlsx?|csv)$/i;

export type Refused = { key: number; file: string; reason: string };
export type Uploads = {
  /** What is being sent now, and how far. */
  sending: { file: string; part: number; parts: number; left: number } | null;
  refused: Refused[];
  queue: File[];
};

const held = new WeakMap<App, Uploads>();
let count = 0;

export function uploadsOf(app: App): Uploads {
  let found = held.get(app);
  if (!found) {
    const fresh: Uploads = $state({ sending: null, refused: [], queue: [] });
    held.set(app, fresh);
    found = fresh;
  }
  return found;
}

function refusal(file: File): string | null {
  if (!KINDS.test(file.name)) return 'Not a statement file. Add a PDF, XLS, XLSX or CSV.';
  if (file.size > LARGEST) return 'Too large. A file can be up to 20 MB.';
  if (!file.size) return 'The file is empty.';
  return null;
}

async function base64(part: Blob): Promise<string> {
  const bytes = new Uint8Array(await part.arrayBuffer());
  let text = '';
  for (let at = 0; at < bytes.length; at += 0x8000)
    text += String.fromCharCode(...bytes.subarray(at, at + 0x8000));
  return btoa(text);
}

async function send(app: App, uploads: Uploads, file: File) {
  const upload = crypto.randomUUID();
  const parts = Math.ceil(file.size / PART);
  for (let part = 0; part < parts; part++) {
    uploads.sending = { file: file.name, part: part + 1, parts, left: uploads.queue.length - 1 };
    const data = await base64(file.slice(part * PART, (part + 1) * PART));
    const { name, input } = act('add_file', { upload, name: file.name, part, parts, data });
    await app.quietly('money', name, input);
  }
}

export async function addFiles(app: App, files: Iterable<File>) {
  if (app.offline || app.locked('money')) return app.toasts.show(app.offlineReason);
  const uploads = uploadsOf(app);
  const idle = !uploads.queue.length;
  for (const file of files) {
    const reason = refusal(file);
    if (reason) uploads.refused.push({ key: ++count, file: file.name, reason });
    else uploads.queue.push(file);
  }
  if (!idle) return;
  while (uploads.queue.length) {
    const file = uploads.queue[0]!;
    try {
      await send(app, uploads, file);
      await app.refresh();
    } catch (error) {
      app.noteFailure(error);
      const reason = messageOf(error) || 'It could not be sent.';
      uploads.refused.push({ key: ++count, file: file.name, reason });
    }
    uploads.queue.shift();
  }
  uploads.sending = null;
}
