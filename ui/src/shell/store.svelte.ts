import { getContext, setContext, tick, untrack } from 'svelte';
import { SvelteMap } from 'svelte/reactivity';
import { moved, ordered } from '../home/figure-order';
import type {
  Api,
  CoreSettings,
  EngineInfo,
  HomeView,
  ItemRef,
  ModuleInfo,
  SettingValue,
  UndoToken,
} from '../lib/client/bindings';
import { CONTRACT } from '../lib/client/bindings';
import { ApiError, type Client } from '../lib/client/client';
import { DEFAULT_SETTINGS } from '../lib/client/defaults';
import type { DeviceInfo, Saved } from '../lib/client/transport';
import type { IconName } from '../lib/design/icons';
import type { Drafts, PanelSpec, UiModule } from '../lib/modules/types';
import { ActivityController } from './activity.svelte';
import { AiController } from './ai.svelte';
import { localNow } from './dates';
import { DevicesController } from './devices.svelte';
import { type TextSize, textSizeOf } from './fit';
import { type Light, lightAt } from './landscape';
import { onItsSide } from './layout';
import { ModalController, refOf } from './modal-controller.svelte';
import { updateLine } from './outdated';
import { ItemReads } from './reads.svelte';
import { parsePane, resolvePane } from './settings-index';
import { Toasts } from './toast-store.svelte';

export type Mode = 'desk' | 'tablet' | 'phone';

export type Layer = {
  id: number;
  back: HTMLElement | null;
  returnFocus?: () => void;
  /** Goes back one step inside the layer; false when there is none left. */
  stepBack?: () => boolean;
} & (
  | { kind: 'item' }
  | { kind: 'panel'; module: string; spec: PanelSpec; anchor: DOMRect | null }
  | { kind: 'settings' }
  | { kind: 'find'; seed: string; target: ItemRef | null }
  | { kind: 'menu'; label: string; rows: MenuRow[]; anchor: DOMRect | null }
  | { kind: 'confirm'; title: string; text: string; yes: string; run: () => void }
  | { kind: 'shortcuts' }
  | { kind: 'adddevice' }
  | { kind: 'why' }
);
type LayerSpec = Layer extends infer L ? (L extends Layer ? Omit<L, 'id' | 'back'> : never) : never;

export type MenuRow = { label: string; icon: IconName; run: () => void };

/** Where the drafts a module keeps are put away on this device. */
export const DRAFTS = 'talaria.drafts';
/** Where the time each module was last changed from this device is kept. */
const CHANGED = 'talaria.changed';
/**
 * Only for a Mac that does not number what it holds, so that no copy can be judged: modules
 * whose saved copy records the past, and so cannot be taken for what is going on now. It may be
 * shown although something may have changed that this device has not heard of.
 */
const PAST_UNJUDGED = new Set(['money']);
export const OFFLINE_REASON = 'Changes are off until the engine answers.';
/** How often a visible page asks again, only while a read has failed. */
const RECHECK = 5000;

export type Handled = { module: string; message: string; undo: UndoToken | null };

/** Until the device has said what it is: taken for an engine, so nothing is compared or kept. */
const UNKNOWN: DeviceInfo = {
  platform: 'web',
  name: '',
  role: 'engine',
  engineName: null,
  removed: false,
  canPair: false,
};

/** Reads one answer, from the engine or from the saved copy. */
type Read = <M extends keyof Api>(method: M, params: Api[M]['params']) => Promise<Api[M]['result']>;

/** Everything one reading brings back. */
type Reading = {
  engine: EngineInfo;
  modules: ModuleInfo[];
  settings: CoreSettings;
  home: HomeView | null;
  data: Record<string, unknown>;
  broken: Record<string, string>;
  /** The modules this reading asked, where it left the rest as they are; `null` for all. */
  asked: string[] | null;
  /** Modules that are on and still to be read, the first screen not waiting for them. */
  rest: string[];
};

/** What one gathering is after. */
type Gathering = {
  fromSaved?: boolean;
  /** Leave the settings alone, and each module held that this does not name. */
  only?: Set<string> | null;
  /** Read no module but the one on this screen; the others come afterwards. */
  first?: string | null;
  /** A reading that has all but its remaining modules. */
  head?: Reading;
  /** Told of each module as soon as it has been read. */
  arrived?: (id: string, data: unknown, broken: string | undefined) => void;
};

/** A module's view being read by itself: `live` once the engine's answer, or its last, is in. */
type ViewRead = { turn: number; live: boolean; done: Promise<void> };

/** A copy with one entry set, or gone where there is no value. */
function put<T>(record: Record<string, T>, key: string, value: T | undefined): Record<string, T> {
  const next = { ...record, [key]: value as T };
  if (value === undefined) delete next[key];
  return next;
}

/** The module a call changes, if it changes one. */
function changes(method: keyof Api, params: unknown): string | undefined {
  if (method === 'module_act') return (params as Api['module_act']['params']).module;
  if (method === 'undo') return (params as Api['undo']['params']).undo.module;
  if (
    method === 'module_setting_set' ||
    method === 'module_set_enabled' ||
    method === 'module_data_remove'
  )
    return (params as { id: string }).id;
  return undefined;
}

/** The same client, telling of every change to a module that may have got through. */
function noting(client: Client, changed: (module: string) => void): Client {
  return {
    ...client,
    async call(method, params) {
      const module = changes(method, params);
      try {
        const answer = await client.call(method, params);
        if (module) changed(module);
        return answer;
      } catch (error) {
        if (module && error instanceof ApiError && error.code === 'unconfirmed') changed(module);
        throw error;
      }
    },
  };
}

/** Settings a companion changes by itself, without the Mac. */
const OWN_LOOK = new Set(['theme', 'textSize']);
/** Said when a change is known never to have reached the Mac. */
const NOT_SENT = 'Your Mac did not answer, so nothing was changed.';
/** A change slower than this shows on the button that asked for it. */
const BUSY_AFTER = 1000;
const CHECKING = 'The connection dropped. Checking with your Mac.';

export const SKELETON_AFTER = 300;
export const phoneBelow = 700;
export const tabletUpTo = 1100;

export function modeFor(width: number): Mode {
  if (width < phoneBelow) return 'phone';
  return width <= tabletUpTo ? 'tablet' : 'desk';
}

/** Everything the interface knows. The engine owns the data; this holds what it last said. */
export class App {
  device = $state.raw<DeviceInfo>(UNKNOWN);
  engine = $state.raw<EngineInfo | null>(null);
  modules = $state.raw<ModuleInfo[]>([]);
  settings = $state.raw<CoreSettings>(DEFAULT_SETTINGS);
  home = $state.raw<HomeView | null>(null);
  data = $state.raw<Record<string, unknown>>({});
  /** Modules whose own data could not be read, with the reason. */
  broken = $state.raw<Record<string, string>>({});

  loading = $state(true);
  slow = $state(false);
  error = $state.raw<ApiError | null>(null);
  /** The engine is not answering. */
  away = $state(false);
  /** What is shown is a saved copy, and the Mac has not yet answered for this start. */
  unchecked = $state(false);
  /** It has been unchecked for long enough to be worth saying. */
  overdue = $state(false);
  /** When what is shown was read, and the time now; both matter only while offline. */
  lastRead = $state(0);
  clock = $state(0);
  /** Module settings as last read, to show while the engine cannot be asked. */
  knownSettings = $state<Record<string, Record<string, SettingValue>>>({});
  /** How many pages of each module's list have been asked for. */
  pages = $state<Record<string, number>>({});

  screen = $state('home');
  /** The item whose full page is up, over its module's screen. */
  page = $state.raw<ItemRef | null>(null);
  /** Each module's own view of its screen. */
  views = $state.raw<Record<string, Record<string, unknown>>>({});
  /** The system's text zoom times the chosen text size. */
  zoom = $state(1);
  /** The window's width; `mode` follows from it, unless the device is a phone. */
  width = $state(1440);
  /** A phone, however it is held (`isHandheld`). */
  handheld = $state(false);
  darkSystem = $state(false);
  filters = $state<Record<string, string>>({});
  layers = $state.raw<Layer[]>([]);
  settingsPane = $state('general');
  settingsMark = $state<string | null>(null);
  /** The page of settings shown was come back to from one of its subpages. */
  settingsReturned = false;
  editingFigures = $state(false);
  /** The sidebar was opened while a screen takes the window. */
  peek = $state(false);
  /** A phone with its own samples is being asked to connect to a Mac. */
  connecting = $state(false);
  /** Why pairing from the address bar failed. */
  pairFailed: string | null = null;

  readonly toasts = new Toasts();
  readonly modal: ModalController;
  readonly devices: DevicesController;
  readonly activity: ActivityController;
  readonly ai: AiController;
  readonly reads: ItemReads;
  readonly host: boolean;
  /** Unsent text. It outlives the modal. */
  #drafts = new SvelteMap<string, string>();
  #scroll: Record<string, number> = {};
  #ids = 0;
  /** Where the list was when a page went over it. */
  #under: { top: number; back: HTMLElement | null; key: string } | null = null;
  /** The newest read of each module's view by itself. */
  #views: Record<string, ViewRead> = {};
  /** Numbers every reading as it is asked for, so that an older answer never lands on a newer. */
  #asks = 0;
  /**
   * What the next reading still has to ask for: the modules named since a reading last landed,
   * or `null`, everything.
   */
  #owed: Set<string> | null = null;
  /** The newest reading shown of everything, and of each module by name. */
  #shownAll = 0;
  #shownOf: Record<string, number> = {};
  /** Modules that are on and have not been read since the app opened. */
  #unread = $state.raw<string[]>([]);
  /** Counts the engines read from, so that nothing of an earlier one lands. */
  #generation = 0;
  /** The newest view reads that missed or reached the Mac. */
  #missed = 0;
  #reached = 0;
  /** When each module was last changed from this device. */
  #changed: Record<string, number> = {};
  /**
   * The last time anything may have changed unheard: the app opening, or the engine's signal,
   * which a phone also gives each time it listens again after being away.
   */
  #unsure = Date.now();
  /** A layer that has just closed, whose focus has not yet gone back. */
  #closing: Layer | null = null;
  #refreshing = 0;
  /** The newest read, and the changes waiting to be applied with whichever read lands. */
  #latest: Promise<void> = Promise.resolve();
  #alongside: (() => void)[] = [];
  #writing = 0;

  readonly client: Client;

  constructor(
    client: Client,
    readonly registry: UiModule[],
    options: { host?: boolean } = {},
  ) {
    this.client = noting(client, (module) => this.#noteChange(module));
    this.host = options.host ?? false;
    this.modal = new ModalController(this);
    this.devices = new DevicesController(this);
    this.activity = new ActivityController(this);
    this.ai = new AiController(this);
    this.reads = new ItemReads(this);
    this.#takeUp();
    try {
      this.#changed = JSON.parse(localStorage.getItem(CHANGED) ?? '{}');
    } catch {
      // Nothing kept that can be read.
    }
  }

  #noteChange(module: string) {
    this.#changed[module] = Date.now();
    try {
      localStorage.setItem(CHANGED, JSON.stringify(this.#changed));
    } catch {
      // No room: it is still known while the app is open.
    }
  }
  /** Whether a saved copy of this module may be shown while the Mac is asked. */
  #mayShow(module: string, { at, current }: Saved): boolean {
    // The phone may not yet have heard of a change made here.
    if (current === false || at <= (this.#changed[module] ?? 0)) return false;
    return current === true || PAST_UNJUDGED.has(module) || at > this.#unsure;
  }

  #keeps(key: string): boolean {
    return this.registry.some((m) => m.keeps?.(key));
  }
  #takeUp() {
    try {
      const kept = JSON.parse(localStorage.getItem(DRAFTS) ?? '{}') as Record<string, unknown>;
      for (const [key, value] of Object.entries(kept))
        if (typeof value === 'string' && this.#keeps(key)) this.#drafts.set(key, value);
    } catch {
      // Nothing kept that can be read.
    }
  }
  #putAway() {
    const kept = [...this.#drafts].filter(([key]) => this.#keeps(key));
    try {
      localStorage.setItem(DRAFTS, JSON.stringify(Object.fromEntries(kept)));
    } catch {
      // No room: it is still held while the app is open.
    }
  }

  get mode(): Mode {
    return this.handheld ? 'phone' : modeFor(this.width);
  }
  /** A phone on its side, where everything that stays is kept low. */
  get sideways(): boolean {
    return this.handheld && onItsSide(this.width);
  }

  /* ---------- reading the engine ---------- */

  /** Changes are off. */
  get offline(): boolean {
    return this.away || this.unchecked;
  }
  /** Why changes are off is said: the usual half second of checking is not. */
  get explains(): boolean {
    return this.away || (this.unchecked && this.overdue);
  }

  /** Ask again while the last read failed and someone is looking. Returns a stop function. */
  recheck(): () => void {
    const timer = setInterval(() => {
      this.clock = Date.now();
      if (document.visibilityState === 'visible') void this.refresh();
    }, RECHECK);
    return () => clearInterval(timer);
  }

  /** A read made outside `refresh` failed. */
  noteFailure(error: unknown) {
    if (!(error instanceof ApiError) || error.code !== 'unreachable' || !this.engine) return;
    this.clock = Date.now();
    this.away = true;
  }

  get age(): string {
    const minutes = Math.floor((this.clock - this.lastRead) / 60_000);
    if (minutes < 1) return 'less than a minute ago';
    return minutes < 60 ? `${minutes} min ago` : `${Math.floor(minutes / 60)} h ago`;
  }

  start(): () => void {
    const timer = setTimeout(() => {
      this.slow = true;
    }, SKELETON_AFTER);
    void this.refresh().finally(() => clearTimeout(timer));
    const stops = [
      this.client.subscribe((modules) => {
        this.#unsure = Date.now();
        void this.refresh(undefined, modules);
      }),
      this.client.onChecking(() => {
        // Asking again takes up to half a minute.
        this.toasts.show(CHECKING, undefined, 35_000);
      }),
      // Silence means not answering, until a read says otherwise.
      this.client.onSilence(() => {
        this.clock = Date.now();
        if (this.engine) this.away = true;
        void this.refresh();
      }),
    ];
    return () => {
      for (const stop of stops) stop();
    };
  }

  async retry() {
    this.error = null;
    this.loading = true;
    this.slow = true;
    await this.refresh();
  }

  /**
   * Read everything, or what `modules` names, then replace what is shown in one step; `alongside`
   * changes with it. Resolves once data at least as new as this request is in place, even if a
   * later request brought it.
   */
  refresh(alongside?: () => void, modules: string[] | null = null): Promise<void> {
    if (alongside) this.#alongside.push(alongside);
    // With nothing on screen to keep, or nothing sure about it, only everything will do.
    if (!modules || !this.engine || this.offline) this.#owed = null;
    else for (const id of modules) this.#owed?.add(id);
    this.#refreshing = ++this.#asks;
    this.#latest = this.#read(this.#refreshing);
    return this.#latest;
  }

  #applyAlongside() {
    for (const change of this.#alongside.splice(0)) change();
  }

  /** Take in what the device now is: leaving or joining a Mac changes everything on screen. */
  #became(device: DeviceInfo) {
    const before = this.loading ? null : this.device.role;
    this.device = device;
    if (before === null || before === device.role) return;
    const joined = device.role === 'companion';
    if (!joined && device.role !== 'none') return;
    // Nothing read from where it was before belongs to where it is now.
    this.closeAll();
    this.ai.reset();
    this.screen = 'home';
    this.page = null;
    this.views = {};
    this.engine = null;
    this.home = null;
    this.data = {};
    this.modules = [];
    this.#views = {};
    this.#owed = null;
    this.#unread = [];
    this.#generation++;
    this.unchecked = false;
    if (joined) this.toasts.show(`Connected to ${this.engineName}.`);
  }

  async #read(turn: number, again = false): Promise<void> {
    const writing = this.#writing;
    try {
      const device = await this.client.device();
      if (turn !== this.#refreshing) return this.#latest;
      this.pairFailed = this.client.pairError() ?? this.pairFailed;
      this.#became(device);
      if (device.role === 'none') return await this.#unconnected(turn);
      const live: Read = (method, params) => this.client.call(method, params);
      // A phone opens on what it last saw, while the Mac is asked.
      if (!this.engine && this.isCompanion) {
        await this.#showSaved(turn);
        if (turn !== this.#refreshing) return this.#latest;
      }
      // A module not read yet is shown as it arrives, whatever becomes of the rest.
      const generation = this.#generation;
      const arrived: Gathering['arrived'] = (id, data, broken) => {
        if (generation === this.#generation) this.#arrive(turn, id, data, broken);
      };
      // With nothing on screen yet, only what the first screen needs is waited for.
      const first = this.engine ? null : this.screen;
      let got = await this.#gather(device, live, {
        only: this.engine ? this.#owed : null,
        first,
        arrived,
      });
      // A view changed since: what that asked for is newer, so it is waited for.
      await this.#viewsAfter(turn);
      if (turn !== this.#refreshing) return this.#latest;
      // Open items are read again for all that was asked, a view of it read since or not.
      let asked = got.asked;
      // A setting being saved right now is newer than what was read.
      let behind = this.#land(got, turn, writing === this.#writing);
      if (got.rest.length) {
        got = await this.#gather(device, live, { only: new Set(got.rest), head: got, arrived });
        await this.#viewsAfter(turn);
        if (turn !== this.#refreshing) return this.#latest;
        asked = got.asked;
        behind = this.#land(got, turn, false) || behind;
      }
      this.reads.refresh(asked);
      void this.toasts.review();
      if (this.devices.watched) void this.devices.load();
      if (this.ai.watched) void this.ai.load();
      if (this.screen === 'activity') void this.activity.load();
      // A view was last read from the saved copy, and the Mac answers again.
      if (behind && !this.away) return this.refresh();
    } catch (error) {
      if (turn !== this.#refreshing) return this.#latest;
      // The device has just learnt it is not paired: ask it what it is now.
      if (!again && (error as ApiError).code === 'not_paired') return this.#read(turn, true);
      if (this.engine) {
        // A view read asked for later may get through, and then the Mac is not away.
        await this.#viewsAfter(turn);
        if (turn !== this.#refreshing) return this.#latest;
        if (turn < this.#reached) return this.refresh();
      }
      this.#applyAlongside();
      this.#owed = null;
      // Keep what was last known, read-only.
      this.clock = Date.now();
      if (this.engine) {
        this.away = true;
        this.unchecked = false;
      } else this.error = error as ApiError;
      this.loading = false;
    }
  }

  /**
   * One module of a reading still under way, where nothing of it is on screen: it cannot be older
   * than what it replaces. The reading still owes it until the whole has landed.
   */
  #arrive(turn: number, id: string, data: unknown, broken: string | undefined) {
    if (!this.#unread.includes(id) || !this.isOn(id)) return;
    // A view asked for since has the last word.
    if ((this.#views[id]?.turn ?? 0) > turn) return;
    if (data === undefined && broken === undefined) return;
    if (data !== undefined) this.data = put(this.data, id, data);
    if (broken !== undefined) this.broken = put(this.broken, id, broken);
    this.#unread = this.#unread.filter((other) => other !== id);
    this.#shownOf[id] = turn;
    this.reads.refresh([id]);
  }

  /**
   * Puts a reading on screen. True if a view asked for since has had no answer from the engine.
   */
  #land(got: Reading, turn: number, settings: boolean): boolean {
    this.#applyAlongside();
    const behind = this.#keepViews(got, turn);
    // A reading that did not ask for the settings has none to show.
    this.#show(got, settings && !got.asked);
    this.#owed = new Set(got.rest);
    if (got.rest.length) this.#unread = got.rest;
    else {
      this.unchecked = false;
      const { asked } = got;
      this.#unread = asked ? this.#unread.filter((id) => !asked.includes(id)) : [];
      if (!asked) this.#shownAll = turn;
    }
    for (const id of got.asked ?? []) this.#shownOf[id] = turn;
    // A view read asked for later has found the Mac away: the next reading will tell.
    if (turn > this.#missed) this.away = false;
    this.lastRead = this.clock = Date.now();
    return behind;
  }

  /** Waits for every view read asked for after a whole reading was. */
  async #viewsAfter(turn: number): Promise<void> {
    let seen = turn;
    for (;;) {
      const newer = Object.values(this.#views).filter((v) => v.turn > seen);
      if (!newer.length) return;
      seen = Math.max(...newer.map((v) => v.turn));
      await Promise.all(newer.map((v) => v.done));
    }
  }

  /**
   * Leaves what is in place for each view asked for after this reading. True if one of them has
   * had no answer from the engine.
   */
  #keepViews(got: Reading, turn: number): boolean {
    let behind = false;
    for (const [id, view] of Object.entries(this.#views)) {
      const on = got.modules.some((m) => m.id === id && m.status.state === 'on');
      if (view.turn < turn || !on) continue;
      if (got.asked) got.asked = got.asked.filter((other) => other !== id);
      else {
        got.data = put(got.data, id, this.data[id]);
        got.broken = put(got.broken, id, this.broken[id]);
      }
      behind ||= !view.live;
    }
    return behind;
  }

  #show(got: Reading, settings: boolean) {
    this.engine = got.engine;
    this.modules = got.modules;
    if (settings) this.settings = got.settings;
    this.home = got.home;
    this.#showModules(got);
    this.error = null;
    this.loading = false;
    const gone = this.noEngine || this.outdated;
    const known = this.screen === 'home' || (this.screen === 'activity' && !gone);
    if (!known && !this.places.includes(this.screen)) this.screen = 'home';
    if (this.page && this.page.module !== this.screen) this.page = null;
  }

  /** The modules' data: all of it replaced, or only that of the modules asked. */
  #showModules({ modules, data, broken, asked }: Reading) {
    if (!asked) {
      this.data = data;
      this.broken = broken;
      return;
    }
    const on = new Set(modules.filter((m) => m.status.state === 'on').map((m) => m.id));
    const merged = <T>(held: Record<string, T>, read: Record<string, T>) => {
      let next: Record<string, T> = {};
      for (const [id, value] of Object.entries(held)) if (on.has(id)) next[id] = value;
      for (const id of asked) next = put(next, id, read[id]);
      return next;
    };
    this.data = merged(this.data, data);
    this.broken = merged(this.broken, broken);
  }

  /** What was last seen, where this device keeps a copy of all the first screen needs. */
  async #showSaved(turn: number): Promise<void> {
    let oldest = Date.now();
    const read = this.#savedReader((at) => {
      oldest = Math.min(oldest, at);
    });
    let got: Reading;
    try {
      got = await this.#gather(this.device, read, { fromSaved: true });
    } catch {
      return;
    }
    if (turn !== this.#refreshing) return;
    // What counts on from when it was read counts from when the copy was.
    for (const [id, data] of Object.entries(got.data))
      if (typeof (data as { readAt?: unknown }).readAt === 'number')
        got.data[id] = { ...(data as object), readAt: oldest };
    this.unchecked = true;
    this.lastRead = oldest;
    this.clock = Date.now();
    // What was not saved of is loading until the Mac has answered for it.
    this.#unread = got.modules.filter((m) => !(m.id in got.data)).map((m) => m.id);
    this.#show(got, true);
  }

  /**
   * Reads the saved copy. An answer read under a contract this interface does not speak, or one
   * that does not fit, is as good as none.
   */
  #savedReader(found?: (at: number) => void, fits: (copy: Saved) => boolean = () => true): Read {
    return async (method, params) => {
      const copy = await this.client.saved(method, params);
      const spoken =
        method === 'module_query'
          ? this.ui((params as Api['module_query']['params']).module)?.contract
          : CONTRACT;
      if (!copy || copy.contract !== spoken || !fits(copy)) {
        throw new ApiError('unreachable', 'Could not reach your Mac.');
      }
      found?.(copy.at);
      return copy.value;
    };
  }

  /**
   * Read the engine and its modules. A module this device does not understand is read from the
   * saved copy, and another core contract stops at the first answer.
   */
  async #gather(device: DeviceInfo, read: Read, how: Gathering = {}): Promise<Reading> {
    const { fromSaved = false, only = null, first = null } = how;
    const companion = device.role === 'companion';
    const { engine, modules, settings, home } = how.head ?? (await this.#head(device, read, only));
    const data: Record<string, unknown> = {};
    const broken: Record<string, string> = {};
    const saved = this.#savedReader();
    const on = modules.filter((m) => m.status.state === 'on' && this.ui(m.id));
    const wanted = on.filter((m) => {
      if (first) return m.id === first;
      return !only || only.has(m.id) || !(m.id in this.data || m.id in this.broken);
    });
    // What has been opened or gone to is asked for first.
    const opened = this.modal.key && refOf(this.modal.key).module;
    const rank = (m: ModuleInfo) => (m.id === opened ? 0 : m.id === this.screen ? 1 : 2);
    wanted.sort((a, b) => rank(a) - rank(b));
    // One that is no longer on is let go of along with those asked.
    const asked = only && [...new Set([...only, ...wanted.map((m) => m.id)])];
    const rest = first ? on.filter((m) => m.id !== first).map((m) => m.id) : [];
    await Promise.all(
      wanted.map(async (m) => {
        const ui = this.ui(m.id)!;
        const differs = companion && m.contract !== ui.contract;
        const from = differs ? saved : read;
        try {
          data[m.id] = await this.#load(ui, from, fromSaved || differs);
        } catch (error) {
          const missing = error instanceof ApiError && error.code === 'unreachable';
          if (missing && !differs && !fromSaved) throw error;
          // Nothing saved for it: its screen says so by being empty.
          if (!missing && !differs) broken[m.id] = messageOf(error);
        }
        how.arrived?.(m.id, data[m.id], broken[m.id]);
      }),
    );
    return { engine, modules, settings, home, data, broken, asked, rest };
  }

  /** All of a reading but the modules' own data. */
  async #head(device: DeviceInfo, read: Read, only: Set<string> | null) {
    const engine = await read('engine_info', null);
    if (device.role === 'companion' && engine.contract !== CONTRACT) {
      const settings = await read('settings_get', null).catch(() => this.settings);
      return { engine, modules: [] as ModuleInfo[], settings, home: null };
    }
    // With no engine there are no modules to ask: only this device's own settings.
    const none = engine.status.state === 'no_engine';
    const [modules, settings, home] = await Promise.all([
      none ? [] : read('modules_list', null),
      only ? this.settings : read('settings_get', null),
      none ? null : read('home', null),
    ]);
    return { engine, modules, settings, home };
  }

  /** Connected to nothing: only what belongs to this device can be read. */
  async #unconnected(turn: number): Promise<void> {
    const settings = await this.client.call('settings_get', null).catch(() => this.settings);
    if (turn !== this.#refreshing) return this.#latest;
    this.#applyAlongside();
    this.settings = settings;
    this.engine = null;
    this.modules = [];
    this.home = null;
    this.data = {};
    this.broken = {};
    this.#owed = new Set();
    this.away = false;
    this.unchecked = false;
    this.error = null;
    this.loading = false;
  }

  #viewOf(id: string) {
    const view = { filter: this.filters[id] ?? '', pages: this.pages[id] ?? 1 };
    return this.views[id] ? { ...view, state: this.views[id] } : view;
  }

  /** A module's data for its view as it is now; `saved`, where `read` is the saved copy. */
  #load(ui: UiModule, read: Read, saved = false): Promise<unknown> {
    return ui.load((name, input = null) => read('module_query', { module: ui.id, name, input }), {
      ...this.#viewOf(ui.id),
      saved,
    });
  }

  /** One item, from the engine, or from the saved copy when it does not answer. */
  async readItem(module: string, id: string): Promise<{ value: unknown; live: boolean }> {
    const ui = this.ui(module)!;
    const open = (read: Read) =>
      ui.open!((name, input = null) => read('module_query', { module, name, input }), id);
    if (this.unchecked && !this.locked(module)) {
      try {
        return { value: await open(this.#savedReader()), live: false };
      } catch {
        // Not saved: the Mac is asked, as ever.
      }
    }
    if (!this.locked(module)) {
      try {
        const value = await open((method, params) => this.client.call(method, params));
        return { value, live: true };
      } catch (error) {
        if (!(error instanceof ApiError) || error.code !== 'unreachable') throw error;
        this.noteFailure(error);
        if (!this.isCompanion) throw error;
      }
    }
    return { value: await open(this.#savedReader()), live: false };
  }

  /** A change nobody is told about, such as marking what has been seen. */
  /** One query of a module's, from the saved copy when the engine does not answer. */
  async readQuery(module: string, name: string, input: unknown = null): Promise<unknown> {
    const params = { module, name, input };
    if (!this.locked(module)) {
      try {
        return await this.client.call('module_query', params);
      } catch (error) {
        if (!(error instanceof ApiError) || error.code !== 'unreachable') throw error;
        this.noteFailure(error);
        if (!this.isCompanion) throw error;
      }
    }
    return this.#savedReader()('module_query', params);
  }

  /** A change asked for from a module's own screen, said when done. */
  async change(
    module: string,
    name: string,
    input: unknown,
    undone?: () => void,
    offered?: (undo: () => void) => void,
  ): Promise<boolean> {
    if (this.locked(module)) {
      this.toasts.show(this.updateLine(this.nameOf(module)));
      return false;
    }
    return this.attempt(async () => {
      const { message, undo } = await this.client.call('module_act', { module, name, input });
      await this.refresh();
      const back = async (token: UndoToken) => {
        if (await this.undoToken(token)) undone?.();
      };
      if (message) this.toasts.show(message, undo ? () => void back(undo) : undefined);
      // Taken back in place, what the message offers is spent.
      if (undo)
        offered?.(() => {
          if (this.toasts.current?.message === message) this.toasts.dismiss();
          void back(undo);
        });
    });
  }

  async quietly(module: string, name: string, input: unknown): Promise<void> {
    await this.client.call('module_act', { module, name, input });
  }

  /** Another filter or page of a module that asks the engine for them. */
  setFilter(id: string, filter: string) {
    this.filters[id] = filter;
    this.pages[id] = 1;
    void this.#reload(id);
  }
  /** A module's own screen changed what it shows, so it is read again from its first page. */
  setView(id: string, patch: Record<string, unknown>, keepPages = false) {
    this.views = { ...this.views, [id]: { ...this.views[id], ...patch } };
    if (!keepPages) this.pages[id] = 1;
    void this.#reload(id);
  }
  showMore(id: string): Promise<void> {
    this.pages[id] = (this.pages[id] ?? 1) + 1;
    return this.#reload(id);
  }
  /** Reads one module for its view. Resolves once data at least as new as this is in place. */
  #reload(id: string): Promise<void> {
    const ui = this.ui(id);
    if (!ui?.queried) return Promise.resolve();
    // Only a module the last reading found on can be read by itself.
    if (!this.away && !(this.engine && this.isOn(id))) return this.refresh();
    const view: ViewRead = { turn: ++this.#asks, live: false, done: Promise.resolve() };
    this.#views[id] = view;
    view.done = this.#readView(ui, view);
    return view.done;
  }

  async #readView(ui: UiModule, asked: ViewRead): Promise<void> {
    const { id } = ui;
    // A newer read of this view, or a whole reading already shown, has the last word.
    const passed = () =>
      this.#views[id] !== asked || Math.max(this.#shownAll, this.#shownOf[id] ?? 0) > asked.turn;
    const newer = () => (this.#views[id] === asked ? undefined : this.#views[id]?.done);
    const saved = this.#savedReader();
    if (!this.away && !this.locked(id)) {
      let answered = false;
      if (this.isCompanion && !this.broken[id]) this.#meanwhile(ui, () => !answered && !passed());
      try {
        const data = await this.#load(ui, (method, params) => this.client.call(method, params));
        answered = true;
        this.#reached = Math.max(this.#reached, asked.turn);
        if (passed()) return newer();
        asked.live = true;
        this.data = put(this.data, id, data);
        if (id in this.broken) this.broken = put(this.broken, id, undefined);
        return;
      } catch (error) {
        answered = true;
        if (passed()) return newer();
        const code = error instanceof ApiError ? error.code : null;
        // A whole reading finds out what this device now is.
        if (code === 'not_paired') return this.refresh();
        if (code !== 'unreachable') {
          this.#reached = Math.max(this.#reached, asked.turn);
          asked.live = true;
          this.data = put(this.data, id, undefined);
          this.broken = put(this.broken, id, messageOf(error));
          return;
        }
        this.#missed = asked.turn;
        this.noteFailure(error);
      }
    }
    try {
      const data = await this.#load(ui, saved, true);
      if (passed()) return newer();
      // A module this device does not understand has no other answer to wait for.
      asked.live = this.locked(id);
      this.data = put(this.data, id, data);
    } catch {
      // Not in the saved copy, which the list says.
    }
  }

  /**
   * A phone shows what it last saw of this very question while the Mac is asked, unless that
   * may no longer be so.
   */
  #meanwhile(ui: UiModule, wanted: () => boolean) {
    // Moves if something changes while the copy is being read.
    const marks = () => `${this.#unsure} ${this.#changed[ui.id]}`;
    const before = marks();
    let oldest = Date.now();
    const read = this.#savedReader(
      (at) => {
        oldest = Math.min(oldest, at);
      },
      (copy) => this.#mayShow(ui.id, copy),
    );
    this.#load(ui, read, true).then(
      (data) => {
        if (!wanted() || marks() !== before) return;
        // What counts on from when it was read counts from when the copy was.
        const timed = typeof (data as { readAt?: unknown }).readAt === 'number';
        this.data = put(this.data, ui.id, timed ? { ...(data as object), readAt: oldest } : data);
      },
      () => {},
    );
  }

  /* ---------- this device ---------- */

  /** The Mac speaks another core contract, so only the update message can be shown. */
  get outdated(): boolean {
    return this.isCompanion && !!this.engine && this.engine.contract !== CONTRACT;
  }
  /** A module this device does not understand: its saved copy is read only. */
  locked(id: string): boolean {
    const info = this.info(id);
    return this.isCompanion && !!info && info.contract !== this.ui(id)?.contract;
  }
  updateLine(what: string): string {
    return updateLine(this.engine?.version ?? __VERSION__, __VERSION__, this.noun, what);
  }
  tryAgain() {
    this.toasts.show('Trying your Mac.');
    void this.refresh();
  }

  /** Why a change was not made. */
  get offlineReason(): string {
    if (!this.explains && this.unchecked)
      return 'Still checking with your Mac. Try again in a moment.';
    return this.isCompanion ? 'Changes are off until your Mac answers.' : OFFLINE_REASON;
  }

  /** There is nothing to show modules from: not connected, asking to be, or no engine at all. */
  get noEngine(): boolean {
    return (
      this.device.role === 'none' || this.connecting || this.engine?.status.state === 'no_engine'
    );
  }
  /** Keyboard hints, the sidebar shortcut, traffic lights and menu bar options are for the Mac. */
  get mac(): boolean {
    return this.device.platform === 'macos';
  }
  /** What to call this device in a sentence. */
  get noun(): string {
    return this.device.platform === 'android' ? 'phone' : 'device';
  }
  get isCompanion(): boolean {
    return this.device.role === 'companion';
  }
  /** The Mac's name, as far as it is known. */
  get engineName(): string {
    return this.device.engineName ?? this.engine?.deviceName ?? 'your Mac';
  }
  get keyHints(): boolean {
    return this.mac && this.mode === 'desk';
  }

  /* ---------- back ---------- */

  /** Ways back within a module's screen, such as out of selecting, newest last. */
  #ways = $state.raw<{ module: string; run: () => void }[]>([]);

  /** Back does this first while its module is on screen. Returns how to withdraw it. */
  wayBack(module: string, run: () => void): () => void {
    const way = { module, run };
    this.#ways = [...untrack(() => this.#ways), way];
    return () => {
      this.#ways = untrack(() => this.#ways).filter((w) => w !== way);
    };
  }

  get #way() {
    return [...this.#ways].reverse().find((w) => w.module === this.screen);
  }

  get canGoBack(): boolean {
    return (
      this.layers.length > 0 ||
      this.editingFigures ||
      this.connecting ||
      !!this.page ||
      !!this.#way ||
      this.screen !== 'home'
    );
  }

  /**
   * The system's Back: close the top layer, then return to Home. False means there is nothing left
   * to close and the host may leave the app.
   */
  handleBack(): boolean {
    const top = this.top;
    if (top) {
      const stepped = top.kind === 'settings' && this.#backInSettings();
      // Inside an item a form closes first, whatever the device.
      const steps = this.mode === 'phone' || top.kind === 'item';
      if (!stepped && !(steps && top.stepBack?.())) this.close(top);
    } else if (this.editingFigures) this.editingFigures = false;
    else if (this.connecting) this.connecting = false;
    else if (this.screen === 'activity') void this.leaveActivity();
    else if (this.page) void this.leavePage();
    else if (this.#way) this.#way.run();
    else if (this.screen !== 'home') void this.go('home');
    else return false;
    return true;
  }

  /** From a subpage to its page, and on a phone from a page to the list. */
  #backInSettings(): boolean {
    const pane = resolvePane(this, this.settingsPane);
    const { page, sub } = parsePane(pane);
    if (sub) this.settingsPane = page;
    else if (this.mode === 'phone' && pane) this.settingsPane = '';
    else return false;
    return true;
  }

  /* ---------- modules ---------- */

  ui(id: string): UiModule | undefined {
    return this.registry.find((m) => m.id === id);
  }
  info(id: string): ModuleInfo | undefined {
    return this.modules.find((m) => m.id === id);
  }
  nameOf(id: string): string {
    return id === 'home' ? 'Home' : (this.info(id)?.name ?? id);
  }
  isOn(id: string): boolean {
    return this.info(id)?.status.state === 'on';
  }
  /** Modules that are turned on, failed ones included so their reason can be read. */
  get active(): ModuleInfo[] {
    return this.modules.filter((m) => m.status.state !== 'off');
  }
  get places(): string[] {
    return this.noEngine ? ['home'] : ['home', ...this.active.map((m) => m.id)];
  }
  get newItems(): { module: string; id: string; label: string; short?: string }[] {
    return this.active.flatMap((m) =>
      this.isOn(m.id) && !this.locked(m.id)
        ? (this.ui(m.id)?.newItems ?? []).map((n) => ({ module: m.id, ...n }))
        : [],
    );
  }
  /** On, and not read yet: its screen is loading, neither empty nor broken. */
  pending(id: string): boolean {
    return (
      !this.away &&
      this.#unread.includes(id) &&
      !(id in this.data) &&
      !(id in this.broken) &&
      this.isOn(id)
    );
  }
  /** Some module is still being read, so what can be searched is not all there. */
  get reading(): boolean {
    return this.modules.some((m) => this.pending(m.id));
  }
  /** Drops an item a screen was asked to show before its module was read. */
  forgetAsked() {
    const id = this.screen;
    if (!this.pending(id) || !this.views[id]) return;
    this.views = { ...this.views, [id]: { ...this.views[id], open: undefined, reply: undefined } };
  }
  /** The Mac is away and the saved copy holds nothing of this module. */
  unsaved(id: string): boolean {
    return this.away && this.isOn(id) && !!this.ui(id) && !(id in this.data);
  }
  moduleData(id: string): unknown {
    return this.data[id] ?? this.ui(id)?.emptyData;
  }

  async setEnabled(id: string, enabled: boolean, quiet = false) {
    const ok = await this.attempt(async () => {
      this.modules = await this.client.call('module_set_enabled', { id, enabled });
      await this.refresh();
    });
    if (!ok || quiet) return;
    const name = this.nameOf(id);
    const status = this.info(id)?.status;
    if (status?.state === 'failed') this.toasts.show(`${name} could not start. ${status.reason}`);
    else if (enabled) this.toasts.show(`${name} is on.`);
    else this.toasts.show(`${name} turned off.`, () => void this.setEnabled(id, true, true));
  }

  /* ---------- changing things ---------- */

  /** The button just pressed, if the next change is its doing. */
  pressed: HTMLButtonElement | null = null;

  /** Waiting items dealt with since the app opened, in the actions' own words. */
  handled = $state.raw<Handled[]>([]);
  /** The modules now being started again. */
  retrying = $state.raw<string[]>([]);

  noteHandled(entry: Handled) {
    this.handled = [...this.handled, entry];
  }

  async retryModule(id: string) {
    if (this.retrying.includes(id)) return;
    this.retrying = [...this.retrying, id];
    await this.attempt(async () => {
      this.modules = await this.client.call('module_set_enabled', { id, enabled: true });
      await this.refresh();
    });
    this.retrying = this.retrying.filter((x) => x !== id);
  }

  removeData(id: string) {
    const name = this.nameOf(id);
    this.confirm(
      `Remove ${name} data?`,
      `Everything Talaria holds for ${name} will be deleted from the engine.`,
      'Remove data',
      () =>
        void this.attempt(async () => {
          const outcome = await this.client.call('module_data_remove', { id });
          this.handled = this.handled.filter((h) => h.module !== id);
          await this.refresh();
          const undo = outcome.undo;
          this.toasts.show(outcome.message, undo ? () => void this.undoToken(undo) : undefined);
        }),
    );
  }

  /** Run a change; say why if it does not happen, unless `handled` takes the error. */
  async attempt(
    change: () => Promise<unknown>,
    handled?: (error: unknown) => boolean,
  ): Promise<boolean> {
    if (this.offline) {
      this.toasts.show(this.offlineReason);
      return false;
    }
    const button = this.pressed;
    this.pressed = null;
    const waiting =
      button && setTimeout(() => button.setAttribute('aria-busy', 'true'), BUSY_AFTER);
    try {
      await change();
      if (this.toasts.current?.message === CHECKING) this.toasts.dismiss();
      return true;
    } catch (error) {
      if (error instanceof ApiError && error.code === 'unreachable') this.away = true;
      // It may or may not have happened: read what is there now.
      if (error instanceof ApiError && error.code === 'unconfirmed') void this.refresh();
      const unsent = this.isCompanion && error instanceof ApiError && error.code === 'unreachable';
      if (!handled?.(error))
        this.toasts.show(unsent ? NOT_SENT : messageOf(error) || 'That could not be done.');
      return false;
    } finally {
      if (waiting) clearTimeout(waiting);
      button?.removeAttribute('aria-busy');
    }
  }

  async undoToken(undo: UndoToken): Promise<boolean> {
    return this.attempt(async () => {
      await this.client.call('undo', { undo });
      this.handled = this.handled.filter((h) => h.undo?.token !== undo.token);
      await this.refresh();
    });
  }

  /** Shown at once, saved through the engine, and put back if that fails. */
  async set(patch: Partial<CoreSettings>): Promise<boolean> {
    const before = this.settings;
    const writing = ++this.#writing;
    // The look of a device that is not the engine is its own, whether or not the Mac answers.
    if (this.device.role !== 'engine' && Object.keys(patch).every((key) => OWN_LOOK.has(key))) {
      this.settings = { ...before, ...patch };
      await this.client.call('settings_set', { patch }).catch(() => {});
      return true;
    }
    if (!this.offline) this.settings = { ...before, ...patch };
    const ok = await this.attempt(async () => {
      const saved = await this.client.call('settings_set', { patch });
      if (writing === this.#writing) this.settings = saved;
    });
    if (!ok) this.settings = before;
    return ok;
  }

  drafts: Drafts = {
    get: (key) => this.#drafts.get(key),
    set: (key, value) => {
      if (value === undefined) this.#drafts.delete(key);
      else this.#drafts.set(key, value);
      if (this.#keeps(key)) this.#putAway();
    },
  };

  /* ---------- figures ---------- */

  /** Modules offering figures, in the user's order. */
  get figureIds(): string[] {
    const offered = (this.home?.figures ?? []).map((f) => f.module);
    const inModuleOrder = this.modules.map((m) => m.id).filter((id) => offered.includes(id));
    return ordered(inModuleOrder, this.settings.figuresOrder);
  }
  get shownFigureIds(): string[] {
    return this.figureIds.filter((id) => !this.settings.figuresHidden.includes(id));
  }
  moveFigure(id: string, to: number) {
    const order = moved(this.figureIds, this.settings.figuresOrder, id, to);
    if (order) void this.set({ figuresOrder: order });
  }
  showFigure(id: string, show: boolean) {
    const hidden = this.settings.figuresHidden.filter((x) => x !== id);
    void this.set({ figuresHidden: show ? hidden : [...hidden, id] });
  }
  async setFiguresCollapsed(collapsed: boolean) {
    this.editingFigures = false;
    void this.set({ figuresCollapsed: collapsed });
    await tick();
    document
      .querySelector<HTMLElement>(`[data-f="${collapsed ? 'showfigs' : 'hidefigs'}"]`)
      ?.focus();
  }

  /* ---------- look ---------- */

  get textSize(): TextSize {
    return textSizeOf(this.settings.textSize);
  }
  get theme(): 'light' | 'dark' {
    if (this.settings.theme !== 'system') return this.settings.theme;
    return this.darkSystem ? 'dark' : 'light';
  }
  /** The quick switch names what you get, judged by what is showing. */
  get themeSwitch() {
    return this.theme === 'dark'
      ? ({ label: 'Light mode', icon: 'sun', next: 'light' } as const)
      : ({ label: 'Dark mode', icon: 'moon', next: 'dark' } as const);
  }
  toggleTheme() {
    void this.set({ theme: this.themeSwitch.next });
  }
  get now() {
    return this.home?.now ?? localNow();
  }
  get light(): Light {
    return this.settings.scene === 'follow' ? lightAt(this.now.time) : this.settings.scene;
  }

  /* ---------- places ---------- */

  async go(place: string) {
    this.closeAll();
    if (place !== this.screen) this.forgetAsked();
    const scroller = document.getElementById('scroll');
    const wasPage = !!this.page;
    this.page = null;
    if (place === this.screen && wasPage) {
      if (scroller) this.#scroll[place] = this.#under?.top ?? 0;
    } else if (place === this.screen) {
      if (scroller) scroller.scrollTop = 0;
    } else {
      if (scroller)
        this.#scroll[this.screen] = wasPage ? (this.#under?.top ?? 0) : scroller.scrollTop;
      this.screen = place;
      this.peek = false;
      this.editingFigures = false;
    }
    void this.refresh();
    await tick();
    if (scroller) scroller.scrollTop = this.#scroll[place] ?? 0;
    document.querySelector<HTMLElement>('[data-places] [aria-current="page"]')?.focus();
  }

  /** An item's full page, over its module's screen. */
  async openPage(ref: ItemRef) {
    if (!this.ui(ref.module)?.page || !this.isOn(ref.module)) return;
    const scroller = document.getElementById('scroll');
    const key = `${ref.module}:${ref.id}`;
    // Where focus goes back to: what opened the dialog the page was asked from.
    const item = this.find('item')?.back ?? (document.activeElement as HTMLElement | null);
    this.closeAll();
    if (!this.page)
      this.#under = {
        top: this.screen === ref.module ? (scroller?.scrollTop ?? 0) : 0,
        back: item,
        key,
      };
    this.screen = ref.module;
    this.page = ref;
    void this.refresh();
    await tick();
    if (scroller) scroller.scrollTop = 0;
    document.querySelector<HTMLElement>('[data-f="back"]')?.focus({ preventScroll: true });
  }

  /** Back to the list, where it was left. */
  async leavePage() {
    if (!this.page) return;
    this.closeAll();
    const under = this.#under;
    this.#under = null;
    this.page = null;
    await tick();
    const scroller = document.getElementById('scroll');
    if (scroller) scroller.scrollTop = under?.top ?? 0;
    const row = [...document.querySelectorAll<HTMLElement>('#col .item')].find(
      (e) => e.dataset.key === under?.key,
    );
    const to =
      row?.querySelector<HTMLElement>('.hit') ??
      (under?.back?.isConnected ? under.back : null) ??
      document.querySelector<HTMLElement>('[data-places] [aria-current="page"]');
    to?.focus({ preventScroll: true });
  }

  /** Activity is a place off the sidebar and tabs, reached from Home and the command menu. */
  async showActivity() {
    this.activity.reset();
    this.#scroll.activity = 0;
    await this.go('activity');
    document.querySelector<HTMLElement>('[data-f="back"]')?.focus({ preventScroll: true });
  }

  /** Back from Activity, to the link it was opened with. */
  async leaveActivity() {
    await this.go('home');
    document.querySelector<HTMLElement>('[data-f="activity"]')?.focus({ preventScroll: true });
  }

  /** The module shown takes the window, as its screen asks. */
  get fills(): boolean {
    return (
      !this.noEngine &&
      !this.outdated &&
      !this.page &&
      this.isOn(this.screen) &&
      !!this.ui(this.screen)?.fills
    );
  }
  get sidebarCollapsed(): boolean {
    return this.fills && this.mode !== 'phone' ? !this.peek : this.settings.sidebarCollapsed;
  }
  toggleSidebar() {
    // While a screen takes the window the sidebar opens for this visit only.
    if (this.fills) this.peek = !this.peek;
    else void this.set({ sidebarCollapsed: !this.settings.sidebarCollapsed });
  }

  /** An item on its module's own screen. */
  async showItem(module: string, id: string, main = false) {
    const show = this.ui(module)?.show;
    if (!show) return;
    this.closeAll();
    this.setView(module, show(id, main), true);
    await this.go(module);
  }

  /* ---------- layers ---------- */

  /** A toast goes inside an open item, settings or a phone's menu sheet, so it covers none of it. */
  get toastSheet(): 'item' | 'settings' | 'menu' | 'panel' | null {
    const top = this.top;
    const kind = top?.kind;
    if (kind === 'menu') return this.mode === 'phone' ? kind : null;
    if (top?.kind === 'panel')
      return top.spec.kind === 'menu' && this.mode !== 'phone' ? null : top.kind;
    return kind === 'item' || kind === 'settings' ? kind : null;
  }

  get top(): Layer | undefined {
    return this.layers[this.layers.length - 1];
  }
  find(kind: Layer['kind']): Layer | undefined {
    return this.layers.find((l) => l.kind === kind);
  }

  open(spec: LayerSpec): Layer {
    // Opened from something that is closing: return to where that would have returned.
    // Down to the element itself: a link in a mail's shadow root can have the focus back.
    let at = document.activeElement;
    while (at?.shadowRoot?.activeElement) at = at.shadowRoot.activeElement;
    const active = at instanceof HTMLElement ? at : null;
    const back = this.#closing ? this.#closing.back : active;
    const layer = { ...spec, id: ++this.#ids, back } as Layer;
    this.layers = [...this.layers, layer];
    return layer;
  }

  close(layer: Layer | undefined) {
    if (!layer || !this.layers.some((l) => l.id === layer.id)) return;
    this.layers = this.layers.filter((l) => l.id !== layer.id);
    if (layer.kind === 'item') this.modal.closed();
    if (layer.kind === 'settings') {
      this.settingsMark = null;
      this.ai.closed();
    }
    if (layer.kind === 'adddevice') this.devices.closed();
    this.#closing = layer;
    void tick().then(() => {
      this.#closing = null;
      // Something opened in its place keeps the focus.
      if (this.layers.some((l) => l.id > layer.id)) return;
      if (layer.returnFocus) layer.returnFocus();
      else if (layer.back?.isConnected) layer.back.focus({ preventScroll: true });
      else if (layer.back?.id)
        document.getElementById(layer.back.id)?.focus({ preventScroll: true });
      // The layout changed under it, and what opened it is no longer there.
      const now = document.activeElement;
      if (!this.top && (now === document.body || now?.closest('.dialog')))
        document
          .querySelector<HTMLElement>('[data-places] [aria-current="page"]')
          ?.focus({ preventScroll: true });
    });
  }

  closeAll() {
    for (const layer of [...this.layers].reverse()) this.close(layer);
  }
  closeMenu() {
    this.close(this.find('menu'));
  }

  openSettings(pane?: string, mark?: string) {
    this.closeMenu();
    this.close(this.find('item'));
    if (!this.find('settings')) this.open({ kind: 'settings' });
    this.settingsPane = pane ?? (this.mode === 'phone' ? '' : 'general');
    this.settingsMark = mark ?? null;
  }

  confirm(title: string, text: string, yes: string, run: () => void) {
    this.open({ kind: 'confirm', title, text, yes, run });
  }
}

export function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : 'Something went wrong.';
}

const KEY = Symbol('app');
export const provideApp = (app: App) => setContext(KEY, app);
export const useApp = () => getContext<App>(KEY);
