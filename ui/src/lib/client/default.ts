import { isTauri } from '@tauri-apps/api/core';
import { browserTransport } from './browser';
import { type Transport, tauriTransport } from './transport';

/** Inside the app, its commands; in a browser, the Mac (or the Sandbox's dev server). */
export const defaultTransport = (): Transport =>
  isTauri() ? tauriTransport() : browserTransport();
