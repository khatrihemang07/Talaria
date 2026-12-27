/** Saving a page's PDF on this device. */
import { isTauri } from '@tauri-apps/api/core';
import { androidSink, downloadSink } from '../../lib/save';
import type { ResumeFile } from './types';

/** The Mac app's window drops downloads, so there the Mac itself saves it to Documents. */
export const savesOnMac = () => !window.TalariaAndroid?.saveStart && isTauri();

/** How much of the file Android is handed at once; a multiple of four keeps base64 whole. */
const PIECE = 262_144;

/** Writes the file and says where it went. */
export async function savePdf(file: ResumeFile): Promise<string> {
  const type = 'application/pdf';
  const sink = window.TalariaAndroid?.saveStart
    ? await androidSink(file.name, type)
    : downloadSink(file.name, type);
  try {
    for (let at = 0; at < file.data.length; at += PIECE)
      sink.write(file.data.slice(at, at + PIECE));
    return sink.finish();
  } catch (error) {
    sink.drop();
    throw error;
  }
}
