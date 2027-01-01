/**
 * What a module supplies to the interface: its list rows, what the modal shows, and its actions.
 * The shell owns everything else.
 */
import type { Component, Snippet } from 'svelte';
import type { Figure, UndoToken } from '../client/bindings';
import type { IconName } from '../design/icons';

export type Tint = 'mail' | 'apply' | 'money' | 'resume' | 'grey';

export type Row = {
  id: string;
  title: string;
  sub: string;
  meta?: string;
  extra?: string;
  /** `meta` is an amount of money. */
  amount?: boolean;
  unread?: boolean;
  /** Show the unread dot column. */
  dot?: boolean;
  /** Something is wrong with it, in two words. */
  flag?: string;
};

export type Section = { label: string; heading?: string; rows: Row[] };

// biome-ignore lint/suspicious/noExplicitAny: a module pairs each component with its own props.
export type Panel = { component: Component<any>; props: Record<string, unknown> };

/** What a button above or below a list does. */
export type ListAction = {
  label: string;
  filter?: string;
  /** Open the module's settings, or the subpage of them named. */
  settings?: boolean | string;
  /** Open one of the module's items, such as its form for adding something. */
  open?: string;
  /** The one thing to do, where a list has nothing in it. */
  style?: 'primary';
  act?: { name: string; input: unknown };
};

export type ListView = {
  count: string;
  /** The first filter is the unfiltered one. */
  filters?: string[];
  summary?: Panel;
  sections: Section[];
  empty: { title: string; text: string; action?: ListAction };
  /** Something about the whole list, said above it. */
  /** `alert`: something just went wrong, so it is announced at once. */
  notice?: { text: string; action?: ListAction; alert?: boolean };
  /** The rows asked for have not arrived. */
  loading?: string;
  /** There is another page. */
  more?: boolean;
};

export type ListContext = {
  /** This device is the engine. */
  onEngine: boolean;
  /** The engine's date, `2026-12-26`. */
  today?: string;
};

/** One item as far as it has been read, for modules that read an item when it is shown. */
export type ItemRead<T = unknown> = {
  state: 'loading' | 'ready' | 'missing' | 'offline' | 'failed';
  /** The last answer, kept while it is read again. */
  value?: T;
  reason?: string;
  /** `value` came from the engine, not the saved copy. */
  live?: boolean;
};

/** A dialog a module draws itself, such as a column's menu or something to watch. */
export type PanelSpec = {
  label: string;
  /**
   * `menu` sits under the button that opened it; `drawer` comes in from the left of a phone; the
   * others are dialogs, sheets on a phone.
   */
  kind: 'menu' | 'modal' | 'wide' | 'drawer';
  component: Panel['component'];
  props?: Record<string, unknown>;
  /** A menu's width, so that it opens wholly on screen. */
  width?: number;
};

/**
 * What a module's own screen, header buttons, bar and panels are given. Everything is read through
 * it, so that a panel stays up to date while it is open.
 */
export type ScreenHost = {
  data<T>(): T;
  /** The layout is a phone's. */
  phone: boolean;
  /** Changes are off: the Mac is away, or this device is behind it. */
  off: boolean;
  /** Why changes are off, or empty. */
  offReason: string;
  onEngine: boolean;
  /** Today and the time, as the engine has them. */
  now: { date: string; time: string };
  /**
   * The screen's own view: what it filters, sorts and folds. It is given to `load`, and stays
   * while the user is elsewhere.
   */
  view<T>(): T | undefined;
  setView(patch: Record<string, unknown>, options?: { keepPages?: boolean }): void;
  /** What is kept while the user is elsewhere and is no part of what is asked for. */
  draft(key: string): string | undefined;
  setDraft(key: string, value: string | undefined): void;
  showMore(): void;
  /** Show an item in the dialog, stepping through `keys` if given. */
  /** `keys` is asked again when stepping nears the end and there are more to load. */
  /** `alone`: it is opened by itself, as an item of no list. */
  /**
   * `waiting`: `keys` is what waits for the user. It is followed as it changes and gone through
   * until it is empty, and this is said then.
   */
  open(
    id: string,
    options?: { keys?: () => string[]; main?: boolean; alone?: boolean; waiting?: string },
  ): void;
  openPage(id: string): void;
  /** Leave a full page for the list. */
  back(): void;
  /**
   * Make Back do this first, while this module is on screen: for places and modes within the
   * screen. Returns how to withdraw it, so an `$effect` can hand it back as its cleanup.
   */
  wayBack(run: () => void): () => void;
  /**
   * Ask for a change and say how it went, with Undo where there is one; `undone` is told once it
   * has been taken back. `offered` is given the way to take it back, where there is one, to offer
   * it in place too.
   */
  act(
    name: string,
    input: unknown,
    undone?: () => void,
    offered?: (undo: () => void) => void,
  ): Promise<boolean>;
  query(name: string, input: unknown): Promise<unknown>;
  panel(spec: PanelSpec, anchor?: Element | null): void;
  openSettings(subpage?: string): void;
  confirm(title: string, text: string, yes: string, run: () => void): void;
  /** Say what just happened. */
  notify(message: string): void;
  /** One more thing to do on the message that is up, beside its Undo. */
  offer(label: string, run: () => void): void;
  /** Something lies over the screen, so keys are not the screen's. */
  covered: boolean;
  /** A change was just made: a second press must not land on what moved under it. */
  guarded: boolean;
  /** What Back does inside the screen; false from it means there is nothing left to close. */
  backStep(step: (() => boolean) | null): void;
  /**
   * For a screen that shows an item itself: read it, and those around it, as the dialog would.
   * `open` then gives what was read, what it offers and what its body is given.
   */
  want(id: string, around?: string[]): void;
  /** `left` is told when an action finished with the item. */
  item(id: string, left?: () => () => void): ScreenItem;
};

export type ScreenItem = {
  read: ItemRead;
  view: ItemView | null;
  host: BodyHost;
  run(action: Action): void;
};

/** A panel is also told how to leave, and may have pages a finger turns on a phone. */
export type PanelHost = ScreenHost & {
  close(): void;
  pages(pager: import('../../shell/sheet').Pager | undefined): void;
};

export type Problem = { field: string | null; message: string };

export type Drafts = {
  get(key: string): string | undefined;
  set(key: string, value: string | undefined): void;
};

export type Action = {
  label: string;
  style?: 'primary' | 'plain' | 'danger';
  /** The one Return runs. */
  main?: boolean;
  /**
   * Cannot be taken back lightly, such as sending: Return alone never runs it and it is never
   * focused for the user. ⌘Return does, as does pressing the button.
   */
  deliberate?: boolean;
  /** Ask the engine to change something. */
  act?: () => { name: string; input: unknown };
  /** Change only what is on screen. */
  run?: () => void;
  /** What the main button says while this is under way, such as "Adding…". */
  doing?: string;
  /** Show another item. */
  open?: { module: string; id: string };
  /** The item opened belongs inside this one: Back returns here. */
  within?: boolean;
  /** Show an item's full page. */
  page?: { module: string; id: string };
  panel?: PanelSpec;
  /** Close the modal. */
  close?: boolean;
  /** Stop an incomplete form before it reaches the engine. */
  check?: () => Problem | null;
  /** Where the engine's refusal of this action is shown. Rules themselves live in the engine. */
  errorField?: string;
  /** A correction: the item stays on screen afterwards. */
  stays?: boolean;
  /** The body already shows what happened, so no message says it again. */
  quiet?: boolean;
  /** The drafts are used up although the item stays; Undo gives them back. */
  spends?: boolean;
  /**
   * May be run again at once: it holds nothing else up while the screen catches up. Its drafts are
   * taken as it is pressed, so a double press sends nothing twice, and come back if it fails.
   */
  again?: boolean;
  /**
   * Run after Undo, in place of simply putting the spent drafts back. True if what was written is
   * in the drafts again.
   */
  undone?: (after: Undone) => Promise<boolean>;
  /** Whether there is nothing left to take back, so the offer of Undo can go. */
  spent?: (
    query: (name: string, input: unknown) => Promise<unknown>,
    token: string,
  ) => Promise<boolean>;
  /** Focus this element (by id) after `run`. */
  focus?: string;
};

/** What a module is given once an action of its own has been taken back. */
export type Undone = {
  /** The token the change was undone with. */
  token: string;
  drafts: Drafts;
  /** Put the drafts the action spent back as they were. */
  restore(): void;
  query(name: string, input: unknown): Promise<unknown>;
  act(name: string, input: unknown): Promise<void>;
};

/** An entry in the command menu for one item. */
export type ItemCommand = {
  label: string;
  icon: IconName;
  key?: string;
  action?: Action;
  /** A second step: pick one of these. */
  choices?: { prompt: string; options: { label: string; hint?: string; action: Action }[] };
};

export type BodyHost = {
  draft(key: string): string | undefined;
  setDraft(key: string, value: string | undefined): void;
  run(action: Action): void;
  /** The module's screen, for a body that does more than its actions. */
  screen: ScreenHost;
  /** Ask before doing something that may not be what it seems. */
  confirm(title: string, text: string, yes: string, run: () => void): void;
  /** Say what just happened, with Undo if it can be taken back. */
  notify(message: string, undo?: () => void): void;
  problem: Problem | null;
  clearProblem(): void;
  /** Changes are off: the Mac is away, or this device is behind it. */
  off: boolean;
  /** Show the J K style number hints. */
  keyHints: boolean;
  /** This is the item the user opened, not one stepped to. */
  arrived: boolean;
  /** The theme is dark. */
  dark: boolean;
  /** This device is the engine. */
  onEngine: boolean;
  /** Take back a change by its token, which may have been made before this screen was. */
  undo(token: UndoToken): Promise<boolean>;
  /**
   * This item's module, to go on asking while something takes its time, such as fetching a file,
   * even once another item is shown. `act` is for changes that say nothing.
   */
  module(): {
    query(name: string, input: unknown): Promise<unknown>;
    act(name: string, input: unknown): Promise<void>;
  };
  /** This device is a phone's app. */
  android: boolean;
};

export type ItemView = {
  title: string;
  meta: string;
  /** Who the item is about, for "For …" in the command menu. */
  name: string;
  body: Panel;
  actions: Action[];
  /** Single keys that act while this item is shown. */
  keys?: Record<string, Action>;
  commands?: ItemCommand[];
  /** Drafts that are spent once the item is finished with, and come back on Undo. */
  drafts?: string[];
  note?: string;
  hints?: string[];
  /** Goes back one step inside the item, such as closing a form; false when there is none. */
  back?: () => boolean;
};

export type ItemContext = {
  drafts: Drafts;
  /** Set when the item was opened to do its main thing, such as writing a reply. */
  wantsMain: boolean;
  /** Whether another module is on. */
  isOn(module: string): boolean;
  /** What `open` has read of this item. */
  read?: ItemRead | undefined;
  /** This device is the engine. */
  onEngine: boolean;
  /** The engine's date, `2026-12-26`. */
  today: string;
  /** One of this module's settings, once read. */
  setting(key: string): string | undefined;
};

export type Entry = { id: string; label: string; hint: string; section: string; search?: false };

export type UiModule<Data = unknown> = {
  id: string;
  /** The generated `CONTRACT` of the module's types: what this screen was written against. */
  contract: string;
  icon: IconName;
  tint: Tint;
  /** Which of the chart colours 1 to 4 its figure's segments take, in order. */
  figureColours?: number[];
  /** Keys that work on this module's items, listed under Shortcuts while it is on. */
  shortcuts?: [what: string, keys: string][];
  /** A figure's words on a phone's small card, where the module's name is not shown. */
  miniLabel?: (figure: Figure) => string;
  /** An example shown under a setting, given the current values. */
  settingExample?: (key: string, value: (key: string) => string) => string | null;
  /** A waiting row's button label where there is little room. */
  shortAction?: (label: string) => string;
  /** Read the module's data through `module_query`. */
  load(
    query: (name: string, input?: unknown) => Promise<unknown>,
    /** `saved`: the answers are a saved copy's, so nothing may be done on the word of them. */
    view?: { filter: string; pages: number; state?: unknown; saved?: boolean },
  ): Promise<Data>;
  /** The engine does the filtering and the paging, so changing either reads again. */
  queried?: boolean;
  list(data: Data, filter: string, context?: ListContext): ListView;
  /** Draws the list itself, under the notice `list` gives. */
  screen?: Component<{ host: ScreenHost }>;
  /**
   * Its screen takes the window: the sidebar is a strip of icons while it shows, there are no
   * hills, and it scrolls in its own panes.
   */
  fills?: true;
  /**
   * Stands for its screen until it has been read, `children` being the loading rows. Only a screen
   * that draws its own header needs one.
   */
  waiting?: Component<{ host: ScreenHost; children: Snippet }>;
  /**
   * It shows its items on its own screen, not in the dialog: the view that does. `main`: the item
   * was opened to do its main thing.
   */
  show?: (id: string, main: boolean) => Record<string, unknown>;
  /** Buttons in the header of its own screen. With them it draws its own way to add. */
  tools?: Component<{ host: ScreenHost }>;
  /** An item's full page, beside the dialog. */
  page?: {
    title(data: Data, id: string, read?: ItemRead): string;
    component: Component<{ id: string; read: ItemRead; host: BodyHost }>;
  };
  /** Something going on, shown above every other screen. `shown` is the item on a full page. */
  bar?(data: Data, shown: string | null): Panel | null;
  /** Read one item when it is shown. `item` is then given what was read. */
  open?(query: (name: string, input?: unknown) => Promise<unknown>, id: string): Promise<unknown>;
  /** A form that shows what the engine holds, so `open` reads it as it would an item. */
  readsForm?(id: string): boolean;
  /** The quiet change to make when an item that was read is first shown. */
  shown?(id: string): { name: string; input: unknown } | null;
  /**
   * Something in what was read is still on its way, so it is worth reading again soon. `long`: it
   * may take minutes, so it is asked after until it ends.
   */
  arriving?(value: unknown): boolean | 'long';
  /**
   * Draws the module's settings page, or the `subpage` of it. `rest` draws the settings the
   * engine describes, which the page places where they belong.
   */
  settings?: Component<{ subpage: string | null; rest?: Snippet }>;
  /**
   * What the module's share of AI use came to in the period, on the usage page. It draws its own
   * group, or nothing where it has nothing to say. `read` changes whenever the page is read again;
   * `open` leaves Settings for the module.
   */
  aiUsage?: Component<{
    host: ScreenHost;
    period: 'month' | 'all';
    read: unknown;
    open: () => void;
  }>;
  /** The names of its subpages by id. */
  subpages?: Record<string, string>;
  /** The rows `settings` draws, and the subpage of each, so that settings search finds them. */
  settingsRows?: { name: string; subpage?: string }[];
  /** Places within the module that the command menu can go to, while they are there to go to. */
  places?(data: Data): { label: string; go: (host: ScreenHost) => void }[];
  /** Ids beginning `new:` are the module's forms for adding something. */
  item(data: Data, id: string, context: ItemContext): ItemView | null;
  /** Every item, for the command menu and for stepping through. */
  entries(data: Data): Entry[];
  /** `short` is the word on a phone's New button. */
  newItems?: { id: string; label: string; short?: string }[];
  emptyData: Data;
  /** The drafts of its kept on this device, so that a reload does not lose them. */
  keeps?: (key: string) => boolean;
};

export function defineModule<Data>(module: UiModule<Data>): UiModule {
  return module as unknown as UiModule;
}
