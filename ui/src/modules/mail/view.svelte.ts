/**
 * The screen's state and what is done from it: the row selected, the mail open, the rows picked,
 * and the changes. Only ids are kept while the user is elsewhere, never anything a mail says.
 */
import type { ScreenHost } from '../../lib/modules/types';
import {
  acts,
  allItems,
  conversation,
  type Item,
  type MailData,
  type View as Shown,
} from './adapter';
import Drawer from './Drawer.svelte';
import { NEW } from './edit';
import Folders from './Folders.svelte';
import Menu from './Menu.svelte';
import MovePicker from './MovePicker.svelte';

const KEPT = 'mail:screen';

type Kept = {
  place?: string;
  selected?: string | null;
  open?: string | null;
  unfolded?: Record<string, boolean>;
  hidden?: boolean;
  top?: number;
};

export class Screen {
  selected = $state<string | null>(null);
  open = $state<string | null>(null);
  picked = $state.raw<string[]>([]);
  selecting = $state(false);
  wide = $state(false);
  /** The summary panel was put away. */
  hidden = $state(false);
  unfolded = $state<Record<string, boolean>>({});
  /** The company the last drop spoke against. */
  offer = $state<string | null>(null);
  /** The sign-in the user said was not theirs. */
  notMe = $state<string | null>(null);
  /** The item whose "Why not?" is up. */
  dropping = $state<string | null>(null);
  /** The mail that is to have its reply box up once read. */
  replying = $state<string | null>(null);
  /** How far down the list was. */
  top = 0;
  /** The list, whose rows say the order everything steps through. */
  list: HTMLElement | null = null;
  /** The rows as they stand. */
  rows = $state.raw<string[]>([]);
  /** Where the selected row was, for when it goes. */
  #at = 0;
  /** Rows expected back after an Undo. */
  #back: { ids: string[]; open: boolean } | null = null;
  #place: string;

  constructor(readonly host: ScreenHost) {
    const kept = JSON.parse(host.draft(KEPT) ?? '{}') as Kept;
    this.#place = this.place;
    this.hidden = kept.hidden ?? false;
    if (kept.place === this.place) this.top = kept.top ?? 0;
    this.unfolded = kept.unfolded ?? {};
    if (kept.place === this.place) {
      this.selected = kept.selected ?? null;
      this.open = kept.open ?? null;
    }
  }

  get data(): MailData {
    return this.host.data<MailData>();
  }
  get view(): Shown {
    return this.host.view<Shown>() ?? {};
  }
  get place(): string {
    return this.view.place ?? 'inbox';
  }

  keep() {
    const kept: Kept = {
      place: this.place,
      selected: this.selected,
      open: this.open,
      unfolded: this.unfolded,
      hidden: this.hidden,
      top: this.top,
    };
    this.host.setDraft(KEPT, JSON.stringify(kept));
  }

  /** Another place was chosen: nothing of the last one is selected, open or picked. */
  placed() {
    if (this.#place === this.place) return;
    this.#place = this.place;
    this.selected = null;
    this.open = null;
    this.picked = [];
    this.selecting = false;
    this.wide = false;
    this.dropping = null;
    this.#at = 0;
    this.top = 0;
  }

  item(id: string | null): Item | undefined {
    return id ? allItems(this.data).find((i) => i.id === id) : undefined;
  }

  go(place: string, q?: string) {
    if (place !== this.place) this.open = null;
    this.host.setView({
      place,
      q: q ?? (place === 'search' ? this.view.q : undefined),
      archived: undefined,
      paged: undefined,
    });
  }

  /** The next page of a section. */
  further(section: string) {
    const paged = this.view.paged ?? {};
    this.host.setView(
      { paged: { ...paged, [section]: (paged[section] ?? 0) + 1 } },
      { keepPages: true },
    );
  }

  /** Bills, payments and things stay in their folder: archiving one is in its menu only. */
  stays(id: string): boolean {
    const place = this.item(id)?.place;
    const section = this.data.overview?.folders
      .flatMap((f) => f.sections)
      .find((s) => s.id === place);
    return ['bill', 'payment', 'thing'].includes(section?.form ?? '');
  }

  /* ---------- the rows ---------- */

  order(): string[] {
    return [...(this.list?.querySelectorAll<HTMLElement>('[data-item]') ?? [])].map(
      (row) => row.dataset.item!,
    );
  }

  row(id: string | null): HTMLElement | null {
    return this.list?.querySelector<HTMLElement>(`[data-item="${CSS.escape(id ?? '')}"]`) ?? null;
  }

  /** The rows changed: the selection stays on its row, else takes the one now in its place. */
  settle() {
    const order = this.order();
    if (order.join() !== this.rows.join()) this.rows = order;
    if (!order.length) return;
    const back = this.#back?.ids.find((id) => order.includes(id));
    if (back && this.#back) {
      this.selected = back;
      if (this.#back.open) this.open = back;
      this.#back = null;
      const at = document.activeElement as HTMLElement | null;
      if (!this.open && (at === document.body || at?.dataset?.item)) this.focus(back);
    } else if (!this.selected || !order.includes(this.selected)) {
      const held = this.open && order.includes(this.open) ? this.open : null;
      this.selected = held ?? order[Math.min(this.#at, order.length - 1)]!;
    }
    this.#at = order.indexOf(this.selected!);
  }

  select(id: string) {
    this.selected = id;
    this.dropping = null;
    this.#at = Math.max(0, this.order().indexOf(id));
  }

  focus(id: string | null = this.selected) {
    const row = this.row(id);
    row?.focus({ preventScroll: true });
    row?.scrollIntoView?.({ block: 'nearest' });
  }

  show(id: string) {
    if (this.order().includes(id)) this.select(id);
    this.open = id;
    this.dropping = null;
  }

  close() {
    const was = this.open;
    this.open = null;
    this.wide = false;
    this.replying = null;
    queueMicrotask(() => this.focus(this.order().includes(was ?? '') ? was : this.selected));
  }

  /** The mail before or after the open one. */
  neighbour(by: number): string | null {
    const order = this.rows.filter((id) => !id.startsWith('group:'));
    const at = order.indexOf(this.open ?? '');
    return at < 0 ? null : (order[at + by] ?? null);
  }

  /** The open mail is about to be finished with: afterwards the next one takes its place. */
  leaving() {
    const was = this.open;
    const next = this.neighbour(1);
    return () => {
      if (this.open !== was) return;
      if (next) this.show(next);
      else this.close();
    };
  }

  pick(id: string, range = false) {
    if (range && this.picked.length) {
      const order = this.order().filter((x) => !x.startsWith('group:'));
      const from = order.indexOf(this.picked.at(-1)!);
      const to = order.indexOf(id);
      if (from >= 0 && to >= 0) {
        const between = order.slice(Math.min(from, to), Math.max(from, to) + 1);
        this.picked = [...new Set([...this.picked, ...between])];
        return;
      }
    }
    this.picked = this.picked.includes(id)
      ? this.picked.filter((x) => x !== id)
      : [...this.picked, id];
  }

  /** What an action is about: what is picked, else the open mail, else the selected row. */
  targets(): string[] {
    if (this.picked.length) return this.picked;
    const one = this.open ?? this.selected;
    return one && !one.startsWith('group:') ? [one] : [];
  }

  /* ---------- changes ---------- */

  /**
   * A change to `ids`. With `leaves` they are finished with: the next row is selected, and the
   * next mail opens in the open one's place.
   */
  async change(change: { name: string; input: unknown }, ids: string[] = [], leaves = false) {
    if (this.host.off) return false;
    const order = this.order();
    const at = order.indexOf(this.selected ?? '');
    const stays = (id: string) => !ids.includes(id);
    const next =
      order.slice(at + 1).find(stays) ?? order.slice(0, Math.max(at, 0)).reverse().find(stays);
    const wasOpen = !!this.open && ids.includes(this.open);
    const after = this.neighbourPast(ids);
    // Read before the rows change: a focused row that goes takes the focus with it.
    const onRow = !!(document.activeElement as HTMLElement | null)?.dataset?.item;
    const done = await this.host.act(change.name, change.input, () => {
      this.#back = { ids, open: wasOpen };
      queueMicrotask(() => this.settle());
    });
    if (!done) return false;
    this.picked = [];
    this.dropping = null;
    if (!leaves) return true;
    if (ids.includes(this.selected ?? '') && next) this.select(next);
    // The focus goes with the selection, or the next key is about another row. The rows may
    // already have changed and moved the selection themselves.
    if (onRow && !wasOpen) queueMicrotask(() => this.focus());
    if (wasOpen) {
      this.open = after;
      if (!after) this.close();
    }
    return true;
  }

  private neighbourPast(ids: string[]) {
    const order = this.order().filter((id) => !id.startsWith('group:'));
    const at = order.indexOf(this.open ?? '');
    return at < 0 ? null : (order.slice(at + 1).find((id) => !ids.includes(id)) ?? null);
  }

  /** What was never sent is in no inbox: there is nothing to archive or star. */
  unsentOnly(id: string) {
    const item = this.item(id);
    return !!item?.unsent && item.count === 1;
  }
  archive(ids = this.targets()) {
    ids = ids.filter((id) => !this.unsentOnly(id));
    if (ids.length) void this.change(acts.archiveAll(ids), ids, true);
  }
  toInbox(ids: string[]) {
    void this.change(acts.backToInbox(ids), ids);
  }
  trash(ids = this.targets()) {
    if (ids.length) void this.change(acts.trash(ids), ids, true);
  }
  done(id: string) {
    void this.change(acts.done([id]), [id], true);
  }
  async drop(id: string, reason: string) {
    if (!(await this.change(acts.drop([id], reason), [id], true))) return;
    // What was said against a company brings an offer to ignore it: shown now, not only on
    // the mail, which has been left.
    const c = await conversation(this.host.query, id).catch(() => null);
    const company = c?.record?.offerIgnore;
    if (!company || c.record?.ignored) return;
    this.offer = company;
    this.host.offer(`Ignore ${company}`, () => this.ignore(company));
  }
  ignore(company: string) {
    this.offer = null;
    void this.change(acts.ignore(company));
  }
  reopen(id: string) {
    void this.change(acts.reopen([id]), [id]);
  }
  star(ids = this.targets()) {
    if (!ids.length) return;
    const on = ids.some((id) => !this.item(id)?.starred);
    void this.change(acts.star(ids, on), ids);
  }
  markUnread(ids = this.targets(), on = true) {
    if (!ids.length) return;
    // Read again only if the user opens it again.
    if (on && this.open && ids.includes(this.open)) this.close();
    void this.change(acts.unread(ids, on), ids);
  }

  move(ids = this.targets()) {
    if (!ids.length || this.host.off) return;
    // Done with what was picked, as after every other change.
    const moved = () => {
      if (!ids.some((id) => this.picked.includes(id))) return;
      this.picked = [];
      this.selecting = false;
    };
    this.host.panel({
      label: 'Move to',
      kind: 'modal',
      component: MovePicker,
      props: { ids, moved },
    });
  }
  folders() {
    this.host.panel({
      label: 'Folders',
      kind: 'drawer',
      component: Drawer,
      props: { screen: this },
    });
  }
  /** `add` opens it at the form for a new folder. */
  manage(add = false) {
    this.host.panel({ label: 'Manage folders', kind: 'wide', component: Folders, props: { add } });
  }
  menu(anchor: Element, entries: { label: string; run: () => void }[]) {
    this.host.panel(
      { label: 'Actions', kind: 'menu', component: Menu, props: { entries } },
      anchor,
    );
  }
  write() {
    this.host.open(NEW);
  }
  reply(id: string) {
    this.show(id);
    this.replying = id;
  }

  async copy(code: string) {
    try {
      await navigator.clipboard.writeText(code);
      // Never the code itself: a message is kept on screen and read out.
      this.host.notify('Copied.');
    } catch {
      this.host.notify('It could not be copied.');
    }
  }
}
