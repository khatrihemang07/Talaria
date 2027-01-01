/** Getting from one part of Transactions to another. */
import { tick } from 'svelte';
import type { ScreenHost } from '../../lib/modules/types';
import { EVERYTHING, type Place, type View, viewOf } from './view';

export const SELECTED = 'money:selected';
export const PAYEE = 'money:payee';
/** Analysis is to be opened at Every month. */
export const EVERY = 'money:every';
/** How far down a place was, until there is that much of it to go back to. */
export const RETURN = 'money:return';
/** What was pressed there, by its `data-at`. */
export const PRESSED = 'money:pressed';
/** The list is to take the keyboard once it is there. */
export const INTO_LIST = 'money:into-list';

/** Another payment to show: `card` is the id of the account whose own list alone has it. */
export type Other = { id: string; date: string; card?: string };

/** `onclickcapture` of a place: remembers what was pressed, for Back to return to. */
export const pressed = (host: ScreenHost) => (e: Event) => {
  const at = (e.target as Element).closest<HTMLElement>('[data-at]')?.dataset.at;
  if (at) host.setDraft(PRESSED, at);
};

/** After Back, and once the place is as high as it was: its height, and what was pressed. */
export async function comeBack(host: ScreenHost, root: HTMLElement | undefined) {
  const top = host.draft(RETURN);
  if (top === undefined) return;
  await tick();
  host.setDraft(RETURN, undefined);
  const page = document.getElementById('scroll');
  if (page) page.scrollTop = Number(top);
  root
    ?.querySelector<HTMLElement>(`[data-at="${host.draft(PRESSED)}"]`)
    ?.focus({ preventScroll: true });
}

/** The day at the head of the list when it was left, and how far below the top it stood. */
const LIST_AT = 'money:list-at';
/** The payment that was open when its panel or dialog led away: its id and day. */
export const LEFT_FROM = 'money:left-from';
/** Both while Back is on its way there. */
export const LIST_BACK = 'money:list-back';

/** Where the list stands, nothing where it is at its top. */
function listPlace(): string | undefined {
  const list = document.querySelector<HTMLElement>('.tx-listpane .lscroll');
  // Its own scroll, or else the page's.
  const box = list?.hasAttribute('data-own') ? list : document.getElementById('scroll');
  if (!list || !box?.scrollTop) return;
  const { top } = box.getBoundingClientRect();
  const bar = list.parentElement?.querySelector('.tx-monthbar')?.getBoundingClientRect().bottom;
  const head = Math.max(top, bar ?? 0) + 1;
  const days = [...list.querySelectorAll<HTMLElement>('[data-day]')];
  const day = days.find((d) => d.getBoundingClientRect().bottom > head);
  const offset = day && day.getBoundingClientRect().top - top;
  // As much is read again as was, or there may be too little under the day to scroll it up.
  return day && JSON.stringify({ day: day.dataset.day, offset, to: days.at(-1)!.dataset.day });
}

/** What Back to the list is to restore: where it stood, and the payment left from. */
export type ListBack = {
  day?: string;
  offset?: number;
  /** The oldest day that was listed. */
  to?: string;
  row?: { id: string; date: string };
};
function leftAt(host: ScreenHost): string | undefined {
  const at = host.draft(LIST_AT);
  const row = host.draft(LEFT_FROM);
  host.setDraft(LEFT_FROM, undefined);
  if (!at && !row) return;
  return JSON.stringify({ ...JSON.parse(at ?? '{}'), row: row && JSON.parse(row) } as ListBack);
}

/** Where a press that changes the place leads from, so that Back returns there. */
function leaving(host: ScreenHost, to: Place): Partial<View> {
  const view = viewOf(host.view());
  if (view.place === to) return {};
  if (view.place === 'transactions') host.setDraft(LIST_AT, listPlace());
  else host.setDraft(TOP, String(document.getElementById('scroll')?.scrollTop ?? 0));
  return { from: view.place };
}
const TOP = 'money:top';
/** A place opened by a press starts at its top. */
function top() {
  const page = document.getElementById('scroll');
  if (page) page.scrollTop = 0;
}

export function goTo(host: ScreenHost, place: Place, what: Partial<View> = {}) {
  host.setView({ ...leaving(host, place), ...what, place });
  top();
}

/** Analysis, at its last part. */
export function showEvery(host: ScreenHost) {
  host.setDraft(EVERY, 'yes');
  goTo(host, 'analysis');
}

/** The keyboard goes to the place now shown, where what was pressed has gone with the last. */
export function focusPlace() {
  // After a dialog that is closing has handed the focus back.
  setTimeout(() => {
    const now = document.querySelector<HTMLElement>('.tx-places [aria-checked="true"]');
    now?.focus({ preventScroll: true });
  });
}

/** The list's filters from before an account's page, whose own list takes their place. */
const LISTED = 'money:listed';
/** How far down Accounts was when a page was opened from it. */
const ACCOUNTS_TOP = 'money:accounts-top';
/** How far down an account's page was when a press on it narrowed its list. */
export const NARROWED_FROM = 'money:narrowed-from';

const onPage = (view: View) => view.place === 'accounts' && !!view.open;
const filtersOf = (view: View) =>
  Object.fromEntries(Object.keys(EVERYTHING).map((k) => [k, view[k as keyof View]]));

/** What closes an account's page that is shown, and puts the list back as it was before it. */
function shut(host: ScreenHost): Partial<View> {
  const shown = onPage(viewOf(host.view()));
  const had = host.draft(LISTED);
  if (shown) {
    host.setDraft(LISTED, undefined);
    host.setDraft(NARROWED_FROM, undefined);
  }
  const filters = shown ? { ...EVERYTHING, ...JSON.parse(had ?? '{}') } : {};
  return { ...filters, open: undefined, via: undefined };
}

/** The page of an account or a group, with its list as it first is. */
export function openAccount(host: ScreenHost, id: string) {
  const view = viewOf(host.view());
  if (!onPage(view)) {
    host.setDraft(LISTED, JSON.stringify(filtersOf(view)));
    const page = document.getElementById('scroll');
    host.setDraft(ACCOUNTS_TOP, String((view.place === 'accounts' && page?.scrollTop) || 0));
  }
  const via = view.place !== 'accounts' ? view.place : onPage(view) ? view.via : undefined;
  goTo(host, 'accounts', { ...EVERYTHING, open: id, via, aperiod: undefined, aspan: undefined });
}
/** From an account's page back to every account, where it was left. */
export function closePage(host: ScreenHost) {
  host.setDraft(RETURN, host.draft(ACCOUNTS_TOP) ?? '0');
  host.setView(shut(host));
}
/** Accounts as they stood on a day. */
export const openDay = (host: ScreenHost, day: string) =>
  goTo(host, 'accounts', { ...shut(host), day });
/** A day of Accounts that a link led to is of that visit only. */
const visited = (view: View) => (view.place === 'accounts' && view.from ? { day: undefined } : {});
/** A place the user picks. */
export const toPlace = (host: ScreenHost, place: Place) =>
  host.setView({ ...shut(host), ...visited(viewOf(host.view())), place, from: undefined });

/** The list, showing only what is asked for. */
export function showList(host: ScreenHost, what: Partial<View> = {}) {
  const from = leaving(host, 'transactions');
  host.setDraft(INTO_LIST, 'yes');
  host.setDraft(LIST_BACK, undefined);
  host.setView({ ...from, place: 'transactions', ...EVERYTHING, ...what });
  top();
}
export const showPayee = (host: ScreenHost, payee: string, name: string) =>
  showList(host, { payee, payeeName: name });

/** What narrows the list of an account's page, each of which Back takes off. */
const NARROWED = ['at', 'tfrom', 'tto', 'category', 'direction', 'payee', 'search'] as const;

/** Back from an account's page, else to the place a press led from. */
export function stepBack(host: ScreenHost) {
  const view = viewOf(host.view());
  if (!onPage(view)) return view.from && goBack(host, view.from);
  return view.via ? goBack(host, view.via) : closePage(host);
}
/** The system's Back: a page whose list is narrowed shows all of it again before it is left. */
export function back(host: ScreenHost) {
  const view = viewOf(host.view());
  if (!onPage(view) || !NARROWED.some((k) => view[k])) return stepBack(host);
  // Back up to what was pressed, where a press narrowed it.
  host.setDraft(RETURN, host.draft(NARROWED_FROM));
  host.setDraft(NARROWED_FROM, undefined);
  host.setView({ ...EVERYTHING });
}

/** Back where a press led from, which goes back down once it is read again. */
export function goBack(host: ScreenHost, place: Place) {
  host.setDraft(RETURN, place === 'transactions' ? undefined : (host.draft(TOP) ?? '0'));
  host.setDraft(INTO_LIST, place === 'transactions' ? 'yes' : undefined);
  host.setDraft(LIST_BACK, place === 'transactions' ? leftAt(host) : undefined);
  const view = viewOf(host.view());
  // Back to a page left for the list: its own list starts unnarrowed again.
  const again = place === 'accounts' && view.open ? EVERYTHING : {};
  host.setView({
    ...(onPage(view) ? shut(host) : again),
    ...visited(view),
    place,
    from: undefined,
  });
}
