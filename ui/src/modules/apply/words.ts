/** What Auto Apply says about a job, in the user's words. */
import { dayBefore, localNow, shortDate } from '../../shell/dates';
import { counted } from '../../shell/words';
import type { ApplyLimits, ApplyProfile, ApplyRow, ApplyState, ApplyStop } from './types';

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
  captcha: 'The site wants to check it is you',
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

/**
 * The engine's line for a job when it knows nothing more about it. It repeats what the heading
 * above it says, so only a line with something of its own is shown under one.
 */
const STOCK = new Set([
  'Waiting its turn',
  'Applied',
  'Has questions for you',
  'Ready for you to look at',
  'Asks for a check only you can do',
  'Asks for a code from your mail',
  'Sent, but nothing confirms it',
  'Could not get through the form',
  'Several jobs at this company: pick',
  'Something outside the job got in the way',
  'The posting is closed',
  'Not for you by its rules',
  'The company takes no more for now',
  'You have applied before',
  'Not applying',
]);
export const saysMore = (line: string) =>
  !!line && !STOCK.has(line) && !/^\d+ questions? for you$/.test(line);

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

export { counted };

/** The limits in one line, or nothing when none is set and remote jobs are fine. */
export function limitsLine({ maxYears, places, remote, graduationYear }: ApplyLimits): string {
  if (maxYears === null && !places.length && remote && graduationYear === null) return '';
  const all = [
    maxYears === null ? '' : `up to ${counted(maxYears, 'year')}`,
    places.join(', '),
    remote ? 'remote' : 'no remote',
    graduationYear === null ? '' : `graduated ${graduationYear}`,
  ].filter(Boolean);
  const line = all.join(', ');
  return `${line[0]!.toUpperCase()}${line.slice(1)}`;
}

/** What each subpage of the settings holds, and what there needs the user. */
export function summaries({ facts, conflicts, gaps, limits, resumes, logins }: ApplyProfile) {
  const usual = resumes.find((r) => r.usual);
  return {
    profile: [
      counted(facts.length, 'fact'),
      conflicts.length ? `${conflicts.length} to settle` : '',
      gaps.length ? `${gaps.length} to fill` : '',
    ]
      .filter(Boolean)
      .join(', '),
    limits: limitsLine({ ...limits, graduationYear: null }) || 'None set',
    resumes: resumes.length
      ? [resumes.length, usual ? `usual: ${usual.name}` : ''].filter(Boolean).join(', ')
      : 'None yet',
    logins: logins.length ? counted(logins.length, 'site') : 'None yet',
  };
}

/** Facts under their headings, in the order the engine gave them. */
export function byGroup<T extends { group: string }>(facts: T[]): [string, T[]][] {
  const out = new Map<string, T[]>();
  for (const fact of facts) out.set(fact.group, [...(out.get(fact.group) ?? []), fact]);
  return [...out];
}
