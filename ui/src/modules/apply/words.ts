/** What Auto Apply says about a job, in the user's words. */
import { dayBefore, localNow, shortDate } from '../../shell/dates';
import type { ApplyRow, ApplyState, ApplyStop } from './types';

/** A moment of the engine's, such as "2026-12-26T09:42": "09:42", "Yesterday", "Tue 22 Dec". */
export function when(at: string, now = new Date()): string {
  const date = at.slice(0, 10);
  const today = localNow(now).date;
  if (date === today) return at.slice(11, 16);
  return date === dayBefore(today) ? 'Yesterday' : shortDate(date);
}

/** A job by its title and company, and by its site until the posting was read. */
export const jobName = (row: ApplyRow) =>
  row.title ? (row.company ? `${row.title} at ${row.company}` : row.title) : row.site;

const FLAGS: Partial<Record<ApplyStop, string>> = {
  stuck: 'Stuck',
  trouble: 'Trouble',
  unclear: 'Not confirmed',
};
export const flagOf = (row: ApplyRow) => (row.stop ? FLAGS[row.stop] : undefined);

export const STATES: Record<ApplyState, string> = {
  queued: 'Queued',
  running: 'Applying now',
  applied: 'Applied',
  stopped: 'Stopped',
};

export const STOPS: Record<ApplyStop, string> = {
  questions: 'It needs your answers',
  review: 'Filled and ready to send',
  captcha: 'The site wants a captcha solved',
  code: 'The site sent you a code or link by mail',
  unclear: 'Did it go through?',
  stuck: 'It could not get through',
  pick: 'Which of these should it apply to?',
  trouble: 'Something got in the way',
  closed: 'The posting is closed',
  not_eligible: 'The posting rules you out',
  company_limit: 'The company takes no more applications for now',
  already_applied: 'The company says you have already applied',
  not_applying: 'You are not applying',
};

export const listNames = (names: string[]) => {
  if (names.length < 3) return names.join(' and ');
  return `${names.slice(0, 2).join(', ')} and ${names.length - 2} more`;
};

/** A conflict's value in use carries a mark, which is no part of the value. */
const USED = / \(used\)$/;
export const conflictValue = (value: string) => ({
  value: value.replace(USED, ''),
  used: USED.test(value),
});

export const counted = (count: number, one: string, many = `${one}s`) =>
  `${count} ${count === 1 ? one : many}`;

/** Facts under their headings, in the order the engine gave them. */
export function byGroup<T extends { group: string }>(facts: T[]): [string, T[]][] {
  const out = new Map<string, T[]>();
  for (const fact of facts) out.set(fact.group, [...(out.get(fact.group) ?? []), fact]);
  return [...out];
}
