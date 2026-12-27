/** Getting from one part of Transactions to another. */
import type { ScreenHost } from '../../lib/modules/types';
import { EVERYTHING, type Place, type View } from './view';

export const SELECTED = 'money:selected';
export const PAYEE = 'money:payee';

export const goTo = (host: ScreenHost, place: Place) => host.setView({ place });

/** The list, showing only what is asked for. */
export function showList(host: ScreenHost, what: Partial<View> = {}) {
  host.setView({ place: 'transactions', ...EVERYTHING, tmonth: undefined, ...what });
}
export const showPayee = (host: ScreenHost, payee: string, name: string) =>
  showList(host, { payee, tmonth: '', search: undefined, payeeName: name });
