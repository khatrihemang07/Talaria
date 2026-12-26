import { dayBefore, localNow, shortDate } from '../../shell/dates';
import type { MailboxState, MailPerson } from './types';

/** A mail's time, on this device's clock: "09:42", "Yesterday", "Tue 22 Dec". */
export function mailWhen(at: string, now = new Date()): string {
  const moment = new Date(at);
  if (Number.isNaN(moment.getTime())) return at;
  const { date, time } = localNow(moment);
  const today = localNow(now).date;
  if (date === today) return time;
  return date === dayBefore(today) ? 'Yesterday' : shortDate(date);
}

export const nameOf = (person: MailPerson) => person.name || person.address;
export const namesOf = (people: MailPerson[]) => people.map(nameOf).join(', ');

export function fileSize(bytes: number): string {
  if (bytes < 1000) return `${bytes} B`;
  if (bytes < 1_000_000) return `${Math.round(bytes / 1000)} KB`;
  return `${(bytes / 1_000_000).toFixed(1)} MB`;
}

/** Why the last try to connect failed, if the engine says. */
export const connectFailure = (status: MailboxState | undefined): string =>
  (status?.state === 'disconnected' && (status as { reason?: string | null }).reason) || '';
