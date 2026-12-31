import { tick } from 'svelte';
import type { ItemRef, UndoToken } from '../lib/client/bindings';
import { ApiError } from '../lib/client/client';
import type { Action, BodyHost, ItemView, Problem } from '../lib/modules/types';
import { haptic } from './host';
import { complete, type ListName, type Queue, restore, step } from './queue';
import Reading from './Reading.svelte';
import { screenHost } from './screen-host';
import type { App } from './store.svelte';

/** A double or held press must never act on the item that has just arrived. */
export const PRESS_GUARD = 400;

/** For an item on a screen: asked before it is finished with, and then told once it is. */
type Leaving = () => () => void;

export const keyOf = (ref: ItemRef) => `${ref.module}:${ref.id}`;
export const refOf = (key: string): ItemRef => {
  const at = key.indexOf(':');
  return { module: key.slice(0, at), id: key.slice(at + 1) };
};

const rows = () => [...document.querySelectorAll<HTMLElement>('#col .item')];
const rowFor = (key: string, list: ListName) => {
  const all = rows().filter((r) => r.dataset.key === key);
  return all.find((r) => r.dataset.list === list) ?? all[0];
};
const focusRow = (row: Element | undefined) =>
  row?.querySelector<HTMLElement>('.hit')?.focus({ preventScroll: true });
const focusDialog = () => document.getElementById('modal')?.focus({ preventScroll: true });

export class ModalController {
  queue = $state.raw<Queue | null>(null);
  problem = $state.raw<Problem | null>(null);
  busy = $state(false);
  /** Another item has taken the place of the one opened. */
  moved = false;
  /** Set when the item was opened to do its main thing. */
  wantsMain = $state(false);
  lastDone = 0;
  /** A finger is turning to another item: nothing may act until it has landed. */
  turning = false;
  /**
   * Going through what waits for the user: what waits now, and what to say once nothing does.
   * The list is followed as it changes, unlike that of rows on a screen.
   */
  #walk: { now: () => string[]; done: string } | null = null;
  #leaving = false;
  /** Where the opened row sat, to find a neighbour if it has gone on closing. */
  #rowIndex = -1;

  constructor(private app: App) {}

  get key(): string | null {
    return this.queue ? (this.queue.keys[this.queue.at] ?? null) : null;
  }

  view(key: string | null = this.key): ItemView | null {
    if (!key) return null;
    const { module, id } = refOf(key);
    const ui = this.app.ui(module);
    if (!ui || !this.app.isOn(module)) return null;
    // A press answers at once: the item says it is being read until its module has been.
    if (this.app.pending(module)) return this.#reading(key);
    return ui.item(this.app.moduleData(module), id, {
      drafts: this.app.drafts,
      wantsMain: this.wantsMain,
      isOn: (other) => this.app.isOn(other),
      read: this.app.reads.get(key),
      onEngine: this.app.device.role === 'engine',
      today: this.app.now.date,
      setting: (name) => {
        const value = this.app.knownSettings[module]?.[name];
        return value === undefined ? undefined : String(value);
      },
    });
  }

  /** Stands for an item whose module is still being read, under what is known of its name. */
  #reading(key: string): ItemView {
    const { module, id } = refOf(key);
    const title =
      this.app.home?.waiting.find((w) => keyOf(w.item) === key)?.title ??
      this.app.ui(module)?.newItems?.find((n) => n.id === id)?.label ??
      'Reading';
    return {
      title,
      meta: '',
      name: title,
      body: { component: Reading, props: {} },
      actions: [],
    };
  }

  /** Why there is nothing to show of an item asked for, where there is a reason to give. */
  missed(module: string, list?: ListName) {
    // Said only where the item could not be read: the screen may still list it.
    if (this.app.locked(module)) {
      this.app.toasts.show(this.app.updateLine(this.app.nameOf(module)));
    } else if (this.app.away) this.app.toasts.show('That is not in the saved copy.');
    else if (list === 'activity') this.app.toasts.show('That is no longer there.');
  }

  get guarded(): boolean {
    return this.turning || Date.now() - this.lastDone < PRESS_GUARD;
  }

  /* ---------- opening ---------- */

  /** The list an item is being opened from: the rows around it, else the waiting items. */
  #queueFor(key: string, list?: ListName): Queue {
    const waiting = (this.app.home?.waiting ?? []).map((w) => keyOf(w.item));
    const asWait = (): Queue => ({ list: 'wait', keys: waiting, at: waiting.indexOf(key) });
    if (list === 'wait' || (!list && this.app.screen === 'home' && waiting.includes(key))) {
      if (waiting.includes(key)) return asWait();
    }
    const found = rows().find((r) => r.dataset.key === key && (!list || r.dataset.list === list));
    if (found) {
      let keys = rows()
        .filter((r) => r.dataset.list === found.dataset.list)
        .map((r) => r.dataset.key!);
      // Activity names an item once per change, and some are no longer there to step to.
      if (found.dataset.list === 'activity') {
        keys = [...new Set(keys)].filter((k) => this.view(k));
      }
      return { list: found.dataset.list as ListName, keys, at: keys.indexOf(key) };
    }
    if (waiting.includes(key)) return asWait();
    const { module } = refOf(key);
    const ui = this.app.ui(module);
    const all = ui
      ? ui.entries(this.app.moduleData(module)).map((e) => keyOf({ module, id: e.id }))
      : [];
    const keys = all.includes(key) ? all : [key];
    return { list: 'all', keys, at: keys.indexOf(key) };
  }

  /** An item its module shows on its own screen is gone to there, and no dialog stays. */
  #elsewhere(key: string, main = false): boolean {
    const { module, id } = refOf(key);
    if (!this.app.ui(module)?.show || id.startsWith('new:') || !this.app.isOn(module)) return false;
    void this.app.showItem(module, id, main);
    return true;
  }

  /** The items this one was opened inside, for Back. */
  #inside: Queue[] = [];

  /** Back to the item this one was opened inside; false where there is none. */
  #stepOut(): boolean {
    const queue = this.#inside.pop();
    if (!queue) return false;
    this.queue = queue;
    this.moved = true;
    this.wantsMain = false;
    this.problem = null;
    void tick().then(focusDialog);
    return true;
  }

  /** The keys being stepped through, as they stand now. */
  #source: (() => string[]) | null = null;
  #extending = false;

  /** With the end of a module's list in sight, ask for its next page and go on into it. */
  async #extend() {
    const queue = this.queue;
    const key = this.key;
    if (!queue || !key || this.#extending || queue.at < queue.keys.length - 2) return;
    if (queue.list !== 'all') return;
    const { module } = refOf(key);
    const ui = this.app.ui(module);
    if (!ui?.list(this.app.moduleData(module), this.app.filters[module] ?? '').more) return;
    this.#extending = true;
    await this.app.showMore(module);
    await tick();
    const source =
      this.#source ??
      (() =>
        rows()
          .filter((r) => r.dataset.list === 'all')
          .map((r) => r.dataset.key!));
    this.#extending = false;
    if (this.queue?.list !== 'all') return;
    const more = source().filter((k) => !this.queue!.keys.includes(k));
    if (more.length) this.queue = { ...this.queue, keys: [...this.queue.keys, ...more] };
  }

  open(
    ref: ItemRef,
    options: {
      list?: ListName;
      main?: boolean;
      keys?: () => string[];
      alone?: boolean;
      waiting?: string;
    } = {},
  ) {
    // Something else was asked for: what was waiting to be shown on a screen no longer is.
    this.app.forgetAsked();
    const key = keyOf(ref);
    const asked = options.keys;
    const source = asked ? () => asked().map((id) => keyOf({ module: ref.module, id })) : null;
    const given = source?.();
    let queue: Queue =
      ref.id.startsWith('new:') || options.alone
        ? { list: 'form', keys: [key], at: 0 }
        : given?.includes(key)
          ? { list: 'all', keys: given, at: given.indexOf(key) }
          : this.#queueFor(key, options.list);
    if (this.#elsewhere(key, options.main)) return;
    let walk: typeof this.walking = null;
    if (options.waiting && source && queue.keys.includes(key)) {
      queue = { ...queue, list: 'wait' };
      walk = { now: source, done: options.waiting };
    } else if (queue.list === 'wait') {
      const now = () => (this.app.home?.waiting ?? []).map((w) => keyOf(w.item));
      walk = { now, done: 'Nothing else is waiting.' };
    }
    this.wantsMain = options.main ?? false;
    this.moved = false;
    if (!this.view(key)) return this.missed(ref.module, options.list);
    this.queue = queue;
    this.#walk = walk;
    this.#inside = [];
    this.#source = given?.includes(key) ? source : null;
    this.problem = null;
    void tick().then(() => this.#extend());
    const row = rowFor(key, queue.list);
    this.#rowIndex = row ? rows().indexOf(row) : -1;
    if (this.app.find('item')) {
      void tick().then(focusDialog);
      return;
    }
    void this.app.refresh();
    const layer = this.app.open({ kind: 'item' });
    layer.stepBack = () => (this.view()?.back?.() ?? false) || this.#stepOut();
    const from = layer.back;
    layer.returnFocus = () => {
      const now = this.#last;
      const current = now && now.list !== 'form' ? rowFor(now.key, now.list) : undefined;
      const all = rows();
      if (current) focusRow(current);
      else if (from?.isConnected && from !== document.body) from.focus({ preventScroll: true });
      else if (this.#rowIndex >= 0 && all.length) {
        focusRow(all[Math.min(this.#rowIndex, all.length - 1)]);
      } else {
        const nav = document.querySelector<HTMLElement>('[data-places] [aria-current="page"]');
        // A form's opener may go with what the form did, as the first button of an empty list.
        const first =
          now?.list === 'form' ? document.querySelector<HTMLElement>('#col button') : null;
        if (first) first.focus({ preventScroll: true });
        else if (all.length && !nav) focusRow(all[0]);
        else nav?.focus({ preventScroll: true });
      }
    };
  }

  #last: { key: string; list: ListName } | null = null;

  /** Called by the shell when the modal's layer goes. Drafts stay. */
  closed() {
    const key = this.key;
    this.#last = key && this.queue ? { key, list: this.queue.list } : null;
    this.queue = null;
    this.#walk = null;
    this.#inside = [];
    this.problem = null;
    this.turning = false;
    this.app.reads.clear();
  }

  close() {
    this.app.close(this.app.find('item'));
  }

  /** Whether what waits is being gone through. */
  get walking() {
    return this.#walk;
  }

  /** It has nothing left to show: it was settled meanwhile. */
  #gone(key: string) {
    return this.app.reads.get(key)?.state === 'missing' || !this.view(key);
  }

  /** The keys of a walk as they should be now: `keep` stays, whatever the list says. */
  #current(keys: string[], keep: string | null) {
    const now = this.#walk!.now();
    const still = keys.filter((k) => k === keep || now.includes(k));
    return [...still, ...now.filter((k) => !still.includes(k) && k !== keep)];
  }

  /**
   * Keeps a walk up to date: what was settled is passed over, the item on screen too once it has
   * nothing to show, and what has begun to wait since is taken in.
   */
  sync() {
    const { queue, key } = this;
    if (!this.#walk || !queue || !key || this.busy || this.turning || this.app.offline) return;
    if (this.#gone(key)) return void this.#leave(key);
    const keys = this.#current(queue.keys, key);
    if (keys.join('\n') !== queue.keys.join('\n'))
      this.queue = { ...queue, keys, at: keys.indexOf(key) };
  }

  /** From an item that was settled to the next that waits, or out with a word. */
  async #leave(key: string) {
    if (this.#leaving) return;
    this.#leaving = true;
    // What waits is asked afresh: the answer that took this away may have brought others.
    await this.app.refresh();
    this.#leaving = false;
    const { queue } = this;
    if (!this.#walk || !queue || this.key !== key || !this.#gone(key)) return;
    const before = queue.keys.slice(0, queue.at);
    const keys = this.#current(queue.keys, null).filter((k) => k !== key);
    if (!keys.length) return this.#allDone();
    // The one that stood after it, else round to what was skipped.
    const at = keys.filter((k) => before.includes(k)).length;
    this.lastDone = Date.now();
    this.moved = true;
    this.problem = null;
    this.queue = { ...queue, keys, at: at < keys.length ? at : 0 };
    void tick().then(focusDialog);
  }

  /** Nothing is left to go through: close, and say so beside what was last said. */
  #allDone() {
    const done = this.#walk!.done;
    const said = this.app.toasts.current;
    this.close();
    this.app.toasts.show(said ? `${said.message} ${done}` : done, said?.undo ?? undefined);
  }

  step(by: number) {
    if (!this.queue || this.turning) return;
    const next = step(this.queue, by);
    if (next === this.queue) return;
    if (this.#elsewhere(next.keys[next.at]!)) return;
    this.queue = next;
    void this.#extend();
    this.moved = true;
    this.wantsMain = false;
    this.problem = null;
    // The control pressed may have gone with the old item.
    void tick().then(() => {
      const dialog = document.getElementById('modal');
      if (dialog && !dialog.contains(document.activeElement)) focusDialog();
    });
  }

  /**
   * The item on screen was dealt with some other way than by one of its actions, such as by the
   * engine a moment later: go on to the next that `still` waits, or close.
   */
  finish(key: string, still: (key: string) => boolean = () => true) {
    if (!this.queue || this.key !== key) return;
    let next = complete(this.queue, key);
    for (const other of next?.keys ?? []) if (next && !still(other)) next = complete(next, other);
    this.lastDone = Date.now();
    this.moved = true;
    this.problem = null;
    if (!next) return this.close();
    this.queue = next;
    void tick().then(focusDialog);
  }

  /* ---------- acting ---------- */

  /** A rule the engine applied: say so beside the field, not in passing. */
  #refused(error: unknown, field: string | undefined): boolean {
    if (!(error instanceof ApiError) || error.code !== 'validation') return false;
    this.problem = { field: field ?? null, message: error.message };
    if (field) document.getElementById(field)?.focus();
    return true;
  }

  /** An action that may be run again at once: it says nothing and holds nothing up. */
  async #send(action: Action, module: string, view: ItemView | null) {
    const { drafts } = this.app;
    const spent = (view?.drafts ?? []).map((k) => [k, drafts.get(k)] as const);
    const { name, input } = action.act!();
    for (const [k] of spent) drafts.set(k, undefined);
    const done = await this.app.attempt(
      async () => {
        await this.app.client.call('module_act', { module, name, input });
        await this.app.refresh();
      },
      (error) => this.#refused(error, action.errorField),
    );
    if (done) return haptic('done');
    // Nothing went, so what was written is still to be sent, unless there is newer.
    for (const [k, v] of spent) if (drafts.get(k) === undefined) drafts.set(k, v);
  }

  /** A module's screen, as a body asks through it. */
  #screen(module: string) {
    const screen = screenHost(this.app, module);
    // What is asked of a module that has gone is dropped: there is nobody to tell.
    const { act, query } = screen;
    screen.act = (name, input) =>
      this.app.isOn(module) ? act(name, input) : Promise.resolve(false);
    screen.query = (name, input) =>
      this.app.isOn(module) ? query(name, input) : Promise.resolve(undefined);
    return screen;
  }

  /** A module's own questions and silent changes, for work that outlasts the item on screen. */
  #asking(module: string) {
    return {
      query: async (name: string, input: unknown) =>
        this.app.isOn(module)
          ? this.app.client.call('module_query', { module, name, input })
          : undefined,
      act: async (name: string, input: unknown) => {
        if (!this.app.isOn(module)) return;
        await this.app.quietly(module, name, input);
        await this.app.refresh();
      },
    };
  }

  /** What a body is given. One not in the dialog, such as a full page, says which item is its. */
  host(of: () => string | null = () => this.key, left?: Leaving): BodyHost {
    const controller = this;
    // The module of the item on screen, kept for a save that comes after the item has gone.
    let last = '';
    const module = () => {
      const key = of();
      if (key) last = refOf(key).module;
      return last;
    };
    module();
    return {
      get screen() {
        return controller.#screen(module());
      },
      draft: (key) => this.app.drafts.get(key),
      setDraft: (key, value) => this.app.drafts.set(key, value),
      run: (action) => void this.run(action, of(), undefined, left),
      confirm: (title, text, yes, run) => this.app.confirm(title, text, yes, run),
      notify: (message, undo) => this.app.toasts.show(message, undo),
      get problem() {
        return controller.problem;
      },
      clearProblem: () => {
        this.problem = null;
      },
      get off() {
        const key = of();
        return controller.app.offline || (!!key && controller.app.locked(refOf(key).module));
      },
      get keyHints() {
        return controller.app.keyHints;
      },
      get arrived() {
        return !controller.moved;
      },
      get dark() {
        return controller.app.theme === 'dark';
      },
      get onEngine() {
        return controller.app.device.role === 'engine';
      },
      undo: (token) => {
        // What the message offers to take back has been.
        this.app.toasts.dismiss();
        return this.app.undoToken(token);
      },
      get android() {
        return controller.app.device.platform === 'android';
      },
      module: () => this.#asking(module()),
    };
  }

  /**
   * Run an action on an item: the one in the modal, or a row on the screen behind it.
   * A reversible change lets the next item take its place; Undo puts it back where it was.
   */
  async run(action: Action, key: string | null = this.key, view = this.view(key), left?: Leaving) {
    if (action.again ? this.turning : this.busy || this.guarded) return;
    if (action.close) return this.close();
    if (action.open) {
      const from = action.within ? this.queue : null;
      const trail = this.#inside;
      this.open(action.open);
      if (from && this.queue !== from) this.#inside = [...trail, from];
      return;
    }
    if (action.page) {
      action.run?.();
      return void this.app.openPage(action.page);
    }
    if (action.panel && key) {
      screenHost(this.app, refOf(key).module).panel(action.panel);
      return;
    }
    if (action.run) {
      action.run();
      if (action.focus) {
        await tick();
        document.getElementById(action.focus)?.focus({ preventScroll: true });
      }
      return;
    }
    if (!action.act || !key) return;
    const problem = action.check?.() ?? null;
    this.problem = problem;
    if (problem) {
      if (problem.field) document.getElementById(problem.field)?.focus();
      return;
    }

    const { module } = refOf(key);
    if (this.app.locked(module)) {
      this.app.toasts.show(this.app.updateLine(this.app.nameOf(module)));
      return;
    }
    if (action.again) return this.#send(action, module, view);
    const inModal = this.key === key;
    /** Shown on the module's own screen, where a refusal can be said beside its field. */
    const inline = !inModal && !!this.app.ui(module)?.show;
    const before = this.queue;
    const index = before?.keys.indexOf(key) ?? -1;
    const list =
      before?.list ??
      (rows().find((r) => r.dataset.key === key)?.dataset.list as ListName | undefined) ??
      'all';
    const behind = rows().findIndex((r) => r.dataset.key === key && r.dataset.list === list);
    const spent = (view?.drafts ?? []).map((k) => [k, this.app.drafts.get(k)] as const);
    const { name, input } = action.act();
    const wasWaiting = (this.app.home?.waiting ?? []).some((w) => keyOf(w.item) === key);

    // Asked before anything changes, while what comes next can still be told.
    const gone = !action.stays ? left?.() : undefined;
    this.busy = true;
    let message = '';
    let undo: UndoToken | null = null;
    const done = await this.app.attempt(
      async () => {
        const outcome = await this.app.client.call('module_act', { module, name, input });
        message = outcome.message;
        undo = outcome.undo;
        // What was sent is cleared only as it leaves the screen, so the form never blanks.
        const clear = () => {
          if (action.stays && !action.spends) return;
          for (const [k, v] of spent)
            if (this.app.drafts.get(k) === v) this.app.drafts.set(k, undefined);
        };
        // Leave the queue first, so the finished item is never drawn again.
        if (!action.stays && this.queue && index >= 0) {
          let drained = false;
          const next = complete(this.queue, key);
          await this.app.refresh(() => {
            clear();
            if (!this.queue) return;
            // What is under the pointer changes now.
            this.lastDone = Date.now();
            this.moved = true;
            const key = next?.keys[next.at];
            // After this read is in place: going there asks for another.
            if (key && this.app.ui(refOf(key).module)?.show) {
              queueMicrotask(() => this.#elsewhere(key));
            } else if (next) this.queue = next;
            // A walk ends by what waits once this is in, not by the list it had.
            else if (this.#walk) drained = true;
            else this.close();
          });
          if (drained && this.queue) {
            const keys = this.#current([], null).filter((k) => k !== key);
            if (keys.length) this.queue = { list: 'wait', keys, at: 0 };
            else {
              message = `${message} ${this.#walk!.done}`.trim();
              this.close();
            }
          }
        } else {
          await this.app.refresh();
          if (action.spends && (this.key === key || inline)) await this.app.reads.again(key);
          clear();
        }
      },
      inModal || inline || this.app.page
        ? (error) => this.#refused(error, action.errorField)
        : undefined,
    );
    this.busy = false;
    if (!done) return;
    haptic('done');
    gone?.();
    if (wasWaiting && !action.stays) this.app.noteHandled({ module, message, undo });

    this.wantsMain = false;
    if (action.stays && action.spends) {
      this.lastDone = Date.now();
      // The button pressed has gone with what it sent.
      await tick();
      if (this.queue && document.activeElement === document.body) focusDialog();
    }
    if (!action.stays) {
      this.lastDone = Date.now();
      await tick();
      if (this.queue) focusDialog();
      else if (!inModal && behind >= 0) {
        const all = rows();
        focusRow(all[Math.min(behind, all.length - 1)]);
      }
    }

    const token = undo as UndoToken | null;
    const reverse = async () => {
      if (!token || !(await this.app.undoToken(token))) return;
      if (action.stays && !action.spends) return;
      const putDrafts = () => {
        for (const [k, v] of spent) this.app.drafts.set(k, v);
      };
      if (action.undone) {
        let back = false;
        const after = { token: token.token, drafts: this.app.drafts, restore: putDrafts };
        await this.app.attempt(async () => {
          back = await action.undone!({ ...after, ...this.#asking(module) });
        });
        if (!back) return;
      } else putDrafts();
      if (action.stays) return;
      // A form that was sent comes back with what was in it.
      if (before?.list === 'form' && !this.queue) return this.open(refOf(key));
      if (before && index >= 0 && this.queue?.list === before.list) {
        this.queue = restore(this.queue, key, index);
        await tick();
        focusDialog();
      } else if (!this.queue) {
        await tick();
        focusRow(rowFor(key, list));
      }
    };
    if (action.quiet) return;
    const past = action.spent;
    this.app.toasts.show(
      message,
      token ? () => void reverse() : undefined,
      undefined,
      token && past ? () => past(this.#asking(module).query, token.token) : undefined,
    );
  }
}
