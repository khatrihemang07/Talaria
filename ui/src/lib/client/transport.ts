import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

/** The device the interface is running on, which need not be the engine. */
export type DeviceInfo = {
  platform: 'macos' | 'android' | 'web';
  name: string;
  /** `none`: not connected to anything. */
  role: 'engine' | 'companion' | 'samples' | 'none';
  engineName: string | null;
  removed: boolean;
  canPair: boolean;
};

/**
 * `contract`: the module's for `module_query`, the engine's for everything else. `current`:
 * whether the engine still holds what it held when this was read, absent where it does not say.
 */
export type Saved<T = unknown> = { value: T; at: number; contract: string; current?: boolean };

export type PairControls = {
  scan(): Promise<DeviceInfo>;
  code(address: string | null, code: string): Promise<DeviceInfo>;
  leave(): Promise<DeviceInfo>;
};

export type Transport = {
  send(method: string, params: unknown): Promise<unknown>;
  subscribe(onChange: () => void): () => void;
  device(): Promise<DeviceInfo>;
  saved?(method: string, params: unknown): Promise<Saved | null>;
  pair?: PairControls;
  onChecking?(listener: () => void): () => void;
  onSilence?(listener: () => void): () => void;
  pairError?(): string | null;
  /** True inside the native app, which alone can offer the menu bar icon and opening at login. */
  host?: boolean;
  /** Tells the app that the first frame is painted, so it can show its window. */
  shown?(): void;
};

/** An event of the native app, as a subscription. */
function on(event: string, run: () => void): () => void {
  const unlisten = listen(event, () => run());
  return () => void unlisten.then((stop) => stop());
}

export function tauriTransport(): Transport {
  return {
    host: true,
    shown: () => void invoke('ready'),
    send: (method, params) => invoke('call', { method, params }),
    device: () => invoke('device'),
    saved: (method, params) => invoke('saved', { method, params }),
    pair: {
      scan: () => invoke('pair_scan'),
      code: (address, code) => invoke('pair_code', { address, code }),
      leave: () => invoke('pair_leave'),
    },
    onChecking: (listener) => on('checking', listener),
    subscribe(onChange) {
      const stop = [on('engine-changed', onChange), on('device-changed', onChange)];
      window.addEventListener('focus', onChange);
      return () => {
        window.removeEventListener('focus', onChange);
        for (const s of stop) s();
      };
    },
  };
}

type Fetcher = (input: string, init: RequestInit) => Promise<Response>;

/** For the sandbox dev server, which has no events: refresh when the window is focused. */
export function httpTransport(fetcher: Fetcher = (input, init) => fetch(input, init)): Transport {
  return {
    // The dev server is the engine of the Mac it runs on, seen from a browser there.
    device: async () => ({
      platform: 'macos',
      name: 'This Mac',
      role: 'engine',
      engineName: null,
      removed: false,
      canPair: false,
    }),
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
