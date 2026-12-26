/**
 * Temporary: the types of docs/companion-link.md that `make bindings` has not written yet.
 * Delete this once bindings.ts and the modules' types.ts carry them.
 */
import type * as B from './bindings';
import type { ItemRef, UndoToken } from './bindings';

export type ErrorCode = B.ErrorCode | 'unreachable' | 'not_paired' | 'unconfirmed';

export type ActivityEntry = {
  id: number;
  module: string | null;
  kind: string;
  title: string;
  detail: string;
  at: string;
  item: ItemRef | null;
  device: string;
  here: boolean;
  state: 'done' | 'failed' | 'unconfirmed' | 'started';
  count: number;
  undo: UndoToken | null;
  undoneAt: string | null;
};
export type ActivityPage = {
  entries: ActivityEntry[];
  next: number | null;
  modules: string[];
  devices: string[];
};

export type DeviceKind = 'android' | 'browser';
export type PairedDevice = {
  id: string;
  name: string;
  kind: DeviceKind;
  connected: boolean;
  lastSeen: string | null;
  current: boolean;
};
export type PairingCode = {
  kind: DeviceKind;
  qr: string;
  qrSize: number;
  address: string;
  code: string;
  secondsLeft: number;
};
export type BrowserAccess = {
  enabled: boolean;
  state:
    | 'off'
    | 'ready'
    | 'not_installed'
    | 'signed_out'
    | 'no_certificates'
    | 'port_in_use'
    | 'failed';
  address: string | null;
};
export type DevicesView = {
  devices: PairedDevice[];
  pairing: PairingCode | null;
  browser: BrowserAccess;
};

export type HomeView = Omit<B.HomeView, 'activity'> & { activity: ActivityEntry[] };
export type EngineInfo = B.EngineInfo & { contract: string };
export type ModuleInfo = B.ModuleInfo & { contract: string };

type Changed = 'engine_info' | 'modules_list' | 'module_set_enabled' | 'home';

export type Api = Omit<B.Api, Changed> & {
  engine_info: { params: null; result: EngineInfo };
  modules_list: { params: null; result: ModuleInfo[] };
  module_set_enabled: { params: { id: string; enabled: boolean }; result: ModuleInfo[] };
  home: { params: null; result: HomeView };
  activity_page: {
    params: { before?: number; module?: string; device?: string; words?: string };
    result: ActivityPage;
  };
  devices_list: { params: null; result: DevicesView };
  device_pair_start: { params: { kind: DeviceKind }; result: DevicesView };
  device_pair_cancel: { params: null; result: DevicesView };
  device_remove: { params: { id: string }; result: DevicesView };
  browser_access_set: { params: { enabled: boolean }; result: DevicesView };
};

export const CONTRACT = 'pending-core';
export const MODULE_CONTRACTS = {
  mail: 'pending-mail',
  apply: 'pending-apply',
  money: 'pending-money',
  resume: 'pending-resume',
} as const;
