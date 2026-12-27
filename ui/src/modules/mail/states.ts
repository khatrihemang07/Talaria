/** How the mailbox stands, in words: what is said above the list and where the list is empty. */
import type { ListAction, ListView } from '../../lib/modules/types';
import { whenSeen } from '../../shell/dates';
import { acts, type MailData } from './adapter';

export function standing(
  data: MailData,
  onEngine: boolean,
): Pick<ListView, 'notice' | 'empty'> & {
  /** Nothing could be fetched yet, so nothing says whether there is mail. */
  unfetched: boolean;
  /** There is no mailbox to show. */
  none: boolean;
} {
  const box = data.mailbox;
  const view: ReturnType<typeof standing> = {
    empty: { title: 'Your inbox is empty', text: 'New mail appears here.' },
    unfetched: false,
    none: false,
  };
  if (!box) return view;
  const connect = { label: 'Connect Google account', settings: 'google' } satisfies ListAction;
  const status = box.status;
  if (status.state === 'disconnected') {
    view.none = true;
    if (status.reason) view.notice = { text: status.reason, alert: true };
    view.empty = onEngine
      ? {
          title: 'No Google account',
          text: 'Connect your Google account to read and send mail here.',
          action: connect,
        }
      : { title: 'No Google account', text: 'Connect it on your Mac to read mail here.' };
  } else if (status.state === 'connecting') {
    view.unfetched = true;
    view.empty = {
      title: 'Connecting',
      text: onEngine
        ? 'Finish signing in to Google in your browser.'
        : 'Your Mac is signing in to Google.',
    };
  } else if (status.state === 'loading') {
    view.unfetched = true;
    const have = `${status.have} ${status.have === 1 ? 'conversation' : 'conversations'} so far.`;
    const again = { label: 'Try again', act: acts.checkNow() };
    if (status.reason) {
      view.notice = { text: `${status.reason} ${have}`, action: again, alert: true };
      view.empty = { title: 'Your mail could not be fetched yet', text: status.reason };
    } else {
      view.notice = { text: `Getting the last 30 days of mail. ${have}` };
      view.empty = { title: 'Getting your mail', text: have };
    }
  } else if (status.state === 'behind') {
    const since = box.checkedAt ? ` Last checked ${whenSeen(box.checkedAt)}.` : '';
    // Never fetched: there is no telling whether the inbox is empty.
    const held = !!(
      data.inbox?.needs.length ||
      data.inbox?.unsure.length ||
      data.overview?.folders.some((f) => f.count)
    );
    const never = !box.checkedAt && !held;
    view.unfetched = !box.checkedAt;
    view.notice = {
      text: `${status.reason}${since}`,
      action: { label: never ? 'Try again' : 'Check now', act: acts.checkNow() },
    };
    if (never) view.empty = { title: 'Your mail could not be fetched yet', text: status.reason };
  } else if (status.state === 'signed_out') {
    view.notice = onEngine
      ? { text: status.reason, action: { label: 'Sign in again', settings: 'google' } }
      : { text: `${status.reason} Sign in again on your Mac.` };
  }
  return view;
}
