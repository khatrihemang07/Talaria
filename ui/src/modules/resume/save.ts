/** Saving a page's PDF on this device: a browser's download, or Android's own file writing. */
import { isTauri } from '@tauri-apps/api/core';
import type { ResumeFile } from './types';

/**
 * The Mac app's window drops downloads, and Resume has no action that saves on the Mac, so there
 * is no way to save from it yet.
 */
export const canSave = () => !!window.TalariaAndroid?.saveStart || !isTauri();

/** How much of the file Android is handed at once; a multiple of four keeps base64 whole. */
const PIECE = 262_144;
const AGAIN = 500;

async function toPhone(file: ResumeFile): Promise<string> {
  const bridge = window.TalariaAndroid;
  const handle = bridge?.saveStart?.(file.name, 'application/pdf');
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
  for (let at = 0; at < file.data.length; at += PIECE) {
    if (!bridge.saveChunk(handle, file.data.slice(at, at + PIECE))) {
      bridge.saveCancel?.(handle);
      throw new Error('The file could not be written.');
    }
  }
  const where = bridge.saveEnd(handle);
  if (!where) throw new Error('The file could not be written.');
  return where;
}

/** Writes the file and says where it went. */
export async function savePdf(file: ResumeFile): Promise<string> {
  if (window.TalariaAndroid?.saveStart) return toPhone(file);
  const bytes = Uint8Array.from(atob(file.data), (c) => c.charCodeAt(0));
  const url = URL.createObjectURL(new Blob([bytes], { type: 'application/pdf' }));
  const link = document.createElement('a');
  link.href = url;
  link.download = file.name;
  link.click();
  // Long after the download has taken it.
  setTimeout(() => URL.revokeObjectURL(url), 60_000);
  return `Saved to your downloads as ${file.name}.`;
}
