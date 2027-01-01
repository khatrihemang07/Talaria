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

/** Where a press that changes the place leads from, so that Back returns there. */
function leaving(host: ScreenHost, to: Place): Partial<View> {
  const view = viewOf(host.view());
  if (view.place === to) return {};
  if (view.place !== 'transactions')
    host.setDraft(TOP, String(document.getElementById('scroll')?.scrollTop ?? 0));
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

/** The page of an account or a group, with its list as it first is. */
export const openAccount = (host: ScreenHost, id: string) =>
  goTo(host, 'accounts', { ...EVERYTHING, open: id, aperiod: undefined, aspan: undefined });
/** Accounts as they stood on a day. */
export const openDay = (host: ScreenHost, day: string) =>
  goTo(host, 'accounts', { day, open: undefined });

/** The list, showing only what is asked for. */
export function showList(host: ScreenHost, what: Partial<View> = {}) {
  const from = leaving(host, 'transactions');
  host.setDraft(INTO_LIST, 'yes');
  host.setView({ ...from, place: 'transactions', ...EVERYTHING, ...what });
  top();
}
export const showPayee = (host: ScreenHost, payee: string, name: string) =>
  showList(host, { payee, payeeName: name });

/** Back where a press led from, which goes back down once it is read again. */
export function goBack(host: ScreenHost, place: Place) {
  host.setDraft(RETURN, place === 'transactions' ? undefined : (host.draft(TOP) ?? '0'));
  host.setDraft(INTO_LIST, place === 'transactions' ? 'yes' : undefined);
  host.setView({ place, from: undefined });
}
