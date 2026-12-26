/**
 * What a module supplies to the interface: its list rows, what the modal shows, and its actions.
 * The shell owns everything else.
 */
import type { Component } from 'svelte';
import type { Figure } from '../client/bindings';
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
};

export type Section = { label: string; heading?: string; rows: Row[] };

// biome-ignore lint/suspicious/noExplicitAny: a module pairs each component with its own props.
export type Panel = { component: Component<any>; props: Record<string, unknown> };

export type ListView = {
  count: string;
  /** The first filter is the unfiltered one. */
  filters?: string[];
  summary?: Panel;
  sections: Section[];
  empty: { title: string; text: string; action?: { label: string; filter: string } };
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
  /** Ask the engine to change something. */
  act?: () => { name: string; input: unknown };
  /** Change only what is on screen. */
  run?: () => void;
  /** Show another item. */
  open?: { module: string; id: string };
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
  /** Focus this element (by id) after `run`. */
  focus?: string;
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
  /** Say what just happened, with Undo if it can be taken back. */
  notify(message: string, undo?: () => void): void;
  problem: Problem | null;
  clearProblem(): void;
  /** Changes are off: the Mac is away, or this device is behind it. */
  off: boolean;
  /** Show the J K style number hints. */
  keyHints: boolean;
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
};

export type ItemContext = {
  drafts: Drafts;
  /** Set when the item was opened to do its main thing, such as writing a reply. */
  wantsMain: boolean;
  /** Whether another module is on. */
  isOn(module: string): boolean;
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
  load(query: (name: string, input?: unknown) => Promise<unknown>): Promise<Data>;
  list(data: Data, filter: string): ListView;
  /** Ids beginning `new:` are the module's forms for adding something. */
  item(data: Data, id: string, context: ItemContext): ItemView | null;
  /** Every item, for the command menu and for stepping through. */
  entries(data: Data): Entry[];
  /** `short` is the word on a phone's New button. */
  newItems?: { id: string; label: string; short?: string }[];
  emptyData: Data;
};

export function defineModule<Data>(module: UiModule<Data>): UiModule {
  return module as unknown as UiModule;
}
