/** Getting from one part of Transactions to another. */
import { tick } from 'svelte';
import type { ScreenHost } from '../../lib/modules/types';
import { EVERYTHING, type Place, type View, viewOf } from './view';

export const SELECTED = 'money:selected';
export const PAYEE = 'money:payee';

/** Where a press that changes the place leads from, so that Back returns there. */
function leaving(host: ScreenHost, to: Place): Partial<View> {
  const view = viewOf(host.view());
  if (view.place === to) return {};
  if (view.place === 'overview')
    host.setDraft(TOP, String(document.getElementById('scroll')?.scrollTop ?? 0));
  return { from: view.place };
}
const TOP = 'money:top';
/** A place opened by a press starts at its top. */
function top() {
  const page = document.getElementById('scroll');
  if (page) page.scrollTop = 0;
}

export function goTo(host: ScreenHost, place: Place) {
  host.setView({ ...leaving(host, place), place });
  top();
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
  const top = place === 'overview' ? Number(host.draft(TOP) ?? 0) : 0;
  await tick();
  const page = document.getElementById('scroll');
  if (page) page.scrollTop = top;
}
