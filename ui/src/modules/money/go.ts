/** Getting from one part of Transactions to another. */
import { tick } from 'svelte';
import type { ScreenHost } from '../../lib/modules/types';
import Choices from './Choices.svelte';
import type { MoneyBalance } from './types';
import { EVERYTHING, type Place, type View, viewOf } from './view';

export const SELECTED = 'money:selected';
export const PAYEE = 'money:payee';
/** Analysis is to be opened at Every month. */
export const EVERY = 'money:every';
/** How far down Analysis was, until there is that much of it to go back to. */
export const RETURN = 'money:return';
/** What was pressed there. */
export const PRESSED = 'money:pressed';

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

/** One account's list up to a day, asking which card where several share the amount. */
export function openAccount(
  host: ScreenHost,
  line: MoneyBalance,
  day: string,
  anchor: Element | null,
) {
  const go = (account: string) => {
    showList(host, { account, tmonth: '', tto: day });
    focusPlace();
  };
  if (line.accounts.length === 1) return go(line.accounts[0]!.id);
  const options = line.accounts.map((a, i) => ({
    value: a.id,
    label: line.endings[i] ? `${a.name} ·· ${line.endings[i]}` : a.name,
  }));
  const props = { title: 'Which card', options, value: '', choose: go };
  host.panel({ kind: 'menu', label: 'Which card', component: Choices, props }, anchor);
}

/** The list, showing only what is asked for. */
export function showList(host: ScreenHost, what: Partial<View> = {}) {
  const from = leaving(host, 'transactions');
  host.setView({ ...from, place: 'transactions', ...EVERYTHING, tmonth: undefined, ...what });
  top();
}
export const showPayee = (host: ScreenHost, payee: string, name: string) =>
  showList(host, { payee, tmonth: '', payeeName: name });

/** Back where a press led from, Overview as far down as it was. */
export async function goBack(host: ScreenHost, place: Place) {
  host.setView({ place, from: undefined });
  const top = place === 'transactions' ? 0 : Number(host.draft(TOP) ?? 0);
  // Analysis is read again, and goes back down once it is there.
  if (place === 'analysis') return host.setDraft(RETURN, String(top));
  await tick();
  const page = document.getElementById('scroll');
  if (page) page.scrollTop = top;
}
