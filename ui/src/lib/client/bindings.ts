// Generated from Rust by `make bindings`. Do not edit by hand.

export type AppError = { code: ErrorCode; message: string; details: string | null };
export type ErrorCode = "validation" | "not_found" | "prerequisite" | "module_failed" | "io" | "internal";

export type Prerequisite = { id: string; label: string; met: boolean };

export type ModuleState =
  | { state: "off" }
  | { state: "on" }
  | { state: "failed"; reason: string };

export type ModuleInfo = {
  id: string;
  name: string;
  description: string;
  prerequisites: Prerequisite[];
  status: ModuleState;
  settings: SettingDef[];
};

export type SettingDef = {
  key: string;
  label: string;
  help: string | null;
  group: string | null;
  control: SettingControl;
};

export type SettingControl =
  | { type: "toggle"; default: boolean }
  | { type: "choice"; default: string; options: { value: string; label: string }[] }
  | { type: "text"; default: string; multiline: boolean; placeholder: string | null };

export type SettingValue = boolean | string;

export type CoreSettings = {
  theme: "system" | "light" | "dark";
  scene: "follow" | "dawn" | "day" | "dusk" | "night";
  sidebarWidth: number;
  sidebarCollapsed: boolean;
  figuresCollapsed: boolean;
  /** Module ids in the order their figures appear on Home. Unlisted modules follow, in registry order. */
  figuresOrder: string[];
  figuresHidden: string[];
  menuBarIcon: boolean;
  openAtLogin: boolean;
};

export type EngineInfo = {
  version: string;
  sandbox: boolean;
  deviceName: string;
  platform: "macos" | "android" | "other";
  /** `no_engine`: this device cannot be the engine and is not connected to one, as on a phone. */
  status: { state: "ready" } | { state: "missing"; prerequisites: Prerequisite[] } | { state: "no_engine" };
  dataFolder: string;
  /** Set when something was recovered at launch, such as an unreadable settings file. */
  notice: string | null;
};

/** Points at one item inside a module. */
export type ItemRef = { module: string; id: string };

export type WaitingItem = {
  item: ItemRef;
  title: string;
  subtitle: string;
  /** Short wait, such as "2 h" or "today". */
  since: string;
  /** Row button label. */
  action: string;
  /** Present when the button can act at once instead of opening the item. */
  quickAct: { name: string; input: unknown } | null;
};

export type Figure = {
  value: string;
  unit: string;
  detail: string | null;
  bar: { segments: { label: string; value: number; display: string }[]; total: number } | null;
  link: { label: string; item: ItemRef } | null;
};

export type ModuleFigures = { module: string; figure: Figure };

/** `date` is an ISO date. */
export type ComingUp = { date: string; title: string; item: ItemRef | null };

export type ActivityEntry = { title: string; detail: string; when: string; item: ItemRef | null; undo: UndoToken | null };

export type HomeView = {
  now: { date: string; time: string };
  waiting: WaitingItem[];
  figures: ModuleFigures[];
  /** Newest unread or new things a module wants noticed, at most three. */
  fresh: { module: string; heading: string; rows: { item: ItemRef; title: string; subtitle: string; when: string }[] }[];
  comingUp: ComingUp[];
  activity: ActivityEntry[];
};

export type UndoToken = { module: string; token: string };
export type Outcome = { message: string; undo: UndoToken | null };

/** Every call: method name, its parameters and its result. */
export type Api = {
  engine_info: { params: null; result: EngineInfo };
  modules_list: { params: null; result: ModuleInfo[] };
  module_set_enabled: { params: { id: string; enabled: boolean }; result: ModuleInfo[] };
  settings_get: { params: null; result: CoreSettings };
  settings_set: { params: { patch: Partial<CoreSettings> }; result: CoreSettings };
  module_settings_get: { params: { id: string }; result: Record<string, SettingValue> };
  module_setting_set: { params: { id: string; key: string; value: SettingValue }; result: Record<string, SettingValue> };
  module_data_remove: { params: { id: string }; result: Outcome };
  home: { params: null; result: HomeView };
  module_query: { params: { module: string; name: string; input: unknown }; result: unknown };
  module_act: { params: { module: string; name: string; input: unknown }; result: Outcome };
  undo: { params: { undo: UndoToken }; result: Outcome };
};
