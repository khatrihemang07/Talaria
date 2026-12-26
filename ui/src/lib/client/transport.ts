import { invoke, isTauri } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

export type Transport = {
  send(method: string, params: unknown): Promise<unknown>;
  subscribe(onChange: () => void): () => void;
  /** True inside the Mac app, which alone can offer the menu bar icon and opening at login. */
  host?: boolean;
  /** Tells the app that the first frame is painted, so it can show its window. */
  shown?(): void;
};

export function tauriTransport(): Transport {
  return {
    host: true,
    shown: () => void invoke('ready'),
    send: (method, params) => invoke('call', { method, params }),
    subscribe(onChange) {
      const unlisten = listen('engine-changed', () => onChange());
      window.addEventListener('focus', onChange);
      return () => {
        window.removeEventListener('focus', onChange);
        void unlisten.then((stop) => stop());
      };
    },
  };
}

type Fetcher = (input: string, init: RequestInit) => Promise<Response>;

/** For the sandbox dev server, which has no events: refresh when the window is focused. */
export function httpTransport(fetcher: Fetcher = (input, init) => fetch(input, init)): Transport {
  return {
    async send(method, params) {
      const response = await fetcher('/call', {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify({ method, params }),
      });
      const text = await response.text();
      if (response.ok) return JSON.parse(text);
      // A body that is not an engine error (a proxy failure, say) fails to parse or has no code.
      throw JSON.parse(text);
    },
    subscribe(onChange) {
      window.addEventListener('focus', onChange);
      return () => window.removeEventListener('focus', onChange);
    },
  };
}

/** Only the Sandbox can run in a plain browser, against its dev server. */
export const defaultTransport = (): Transport =>
  __SANDBOX__ && !isTauri() ? httpTransport() : tauriTransport();
