/** What Auto Apply says about a job, in the user's words. */

import type { IconName } from '../../lib/design/icons';
import { dayBefore, shortDate } from '../../shell/dates';
import { counted } from '../../shell/words';
import type {
  ApplyBasis,
  ApplyColumn,
  ApplyLimits,
  ApplyProfile,
  ApplyRow,
  ApplyStage,
  ApplyState,
  ApplyStop,
} from './types';

/** The engine's day, which its moments are read against; a device's own may differ. */
export const todayOf = (list: object | null | undefined, now: { date: string }) =>
  (list as { today?: string } | null | undefined)?.today ?? now.date;

/** A moment of the engine's, such as "2026-12-26T09:42": "09:42", "Yesterday", "Tue 22 Dec". */
export function when(at: string, today: string): string {
  const date = at.slice(0, 10);
  if (date === today) return at.slice(11, 16) || 'Today';
  return date === dayBefore(today) ? 'Yesterday' : shortDate(date);
}

/** A job by its title and company, and by its site until the posting was read. */
export const jobName = (row: { title: string; company: string; site: string }) =>
  row.title ? (row.company ? `${row.title} at ${row.company}` : row.title) : row.site;

/** The title once the posting is read, the site until then. */
export const titleOf = (row: ApplyRow) => row.title || row.site;
/** The company, or the job's number on the site while there is none. */
export const underTitle = (row: { company: string; number: string }) =>
  row.company || (/^\d+$/.test(row.number) ? `job ${row.number}` : row.number);

export const STATES: Record<ApplyState, string> = {
  ready: 'Ready',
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

export const STAGES: { id: ApplyStage; short: string; name: string }[] = [
  { id: 'ready', short: 'Ready', name: 'Ready to start' },
  { id: 'queued', short: 'Queued', name: 'Queued' },
  { id: 'needs_you', short: 'Needs you', name: 'Needs you' },
  { id: 'applied', short: 'Applied', name: 'Applied' },
  { id: 'over', short: 'Over', name: 'Over' },
];

export const GROUPS = [
  { value: 'stage', label: 'Stage' },
  { value: 'date', label: 'Date' },
  { value: 'none', label: 'None' },
];

/** The State column's few words for why a job stopped. */
const SHORT: Record<ApplyStop, string> = {
  questions: 'Needs answers',
  review: 'Review',
  captcha: 'Captcha',
  code: 'Code',
  unclear: 'Not confirmed',
  stuck: 'Stuck',
  pick: 'Needs a choice',
  trouble: 'Trouble',
  closed: 'Closed',
  not_eligible: 'Ruled out',
  company_limit: 'Company limit',
  already_applied: 'Already applied',
  not_applying: 'Not applying',
};

export type Mark = { label: string; tone: 'ok' | 'ask' | 'bad' | 'plain'; icon: IconName };
const ICON_OF: Partial<Record<ApplyStop, IconName>> = {
  questions: 'question',
  review: 'eye',
  code: 'mail',
  captcha: 'shield',
  pick: 'fork',
  already_applied: 'copy',
};
const BAD: ApplyStop[] = ['stuck', 'trouble', 'unclear'];
const NEEDS: ApplyStop[] = ['questions', 'review', 'captcha', 'code', 'pick'];

export function markOf(row: ApplyRow): Mark {
  if (row.again) return { label: 'Stopped by you', tone: 'plain', icon: 'pause' };
  if (row.stop) {
    const label = SHORT[row.stop];
    if (BAD.includes(row.stop)) return { label, tone: 'bad', icon: 'warn' };
    if (NEEDS.includes(row.stop)) return { label, tone: 'ask', icon: ICON_OF[row.stop] ?? 'warn' };
    return { label, tone: 'plain', icon: ICON_OF[row.stop] ?? 'ban' };
  }
  const icons: Record<ApplyState, IconName> = {
    ready: 'plus',
    queued: 'activity',
    running: 'apply',
    applied: 'check',
    stopped: 'close',
  };
  const tone = row.state === 'applied' || row.state === 'running' ? 'ok' : 'plain';
  return { label: STATES[row.state], tone, icon: icons[row.state] };
}

/** A waiting row's one button. */
export const ACT_WORDS: Partial<Record<ApplyStop, string>> = {
  questions: 'Answer',
  review: 'Review',
  captcha: 'Open page',
  code: 'Get the code',
  unclear: 'Check',
  stuck: 'Tell it',
  pick: 'Choose',
  trouble: 'Look',
};

/** What a column after Updated, or Added, says in a row. */
export function cellOf(row: ApplyRow, column: ApplyColumn, today: string): string {
  switch (column) {
    case 'added':
      return when(row.added, today);
    case 'applied':
      return row.applied ? when(row.applied, today) : '';
    case 'place':
      return row.place;
    case 'pay':
      return row.pay ?? '';
    case 'experience':
      return row.experience ?? '';
    case 'fit':
      return row.fit ? `${row.fit.met} of ${row.fit.of}` : '';
    case 'attempts':
      return row.attempts ? String(row.attempts) : '';
    case 'site':
      return row.site;
    case 'time':
      return row.seconds ? lasted(row.seconds) : '';
    case 'cost':
      return row.usd ? money(row.usd) : '';
    default:
      return '';
  }
}

const BANDS: Record<string, string> = {
  'time:none': 'No attempts',
  'time:under_1': 'Under 1 min',
  'time:1_to_3': '1 to 3 min',
  'time:over_3': 'Over 3 min',
  'cost:none': 'Nothing',
  'cost:under_10': 'Under $0.10',
  'cost:10_to_30': '$0.10 to $0.30',
  'cost:over_30': 'Over $0.30',
};

/** What a column's filter offers comes as a key or the value itself; this is it in words. */
export function choiceWords(column: ApplyColumn, key: string): string {
  if (column === 'state') return SHORT[key as ApplyStop] ?? STATES[key as ApplyState] ?? key;
  if (column === 'job') return key || 'Not read yet';
  if (column === 'fit') return key ? key.replace('/', ' of ') : 'Not known';
  return BANDS[`${column}:${key}`] ?? (key || 'Not said');
}

export const BASIS: Record<ApplyBasis, string> = {
  stated: 'Profile',
  worked_out: 'Worked out',
  supported: 'From your resume',
  default: 'Usual answer',
  you: 'You',
};

const NOTED: Record<string, string> = {
  pay: 'Pay',
  experience: 'Experience',
  place: 'Place',
  office: 'Office',
  kind: 'Kind',
  posted: 'Posted',
  closes: 'Closes',
  contact: 'Contact',
  applicants: 'Applicants',
  process: 'Interview',
  bond: 'Bond',
  shifts: 'Shifts',
  travel: 'Travel',
  fee: 'Fee',
  unpaid: 'Unpaid',
  other: 'Also',
};
export const notedName = (name: string) => NOTED[name] ?? name;

/** "1:20" since an attempt began. */
export const clock = (seconds: number) =>
  `${Math.floor(seconds / 60)}:${String(Math.floor(seconds % 60)).padStart(2, '0')}`;
/** "45 s", "2 min 5 s". */
export const lasted = (seconds: number) =>
  seconds < 60
    ? `${seconds} s`
    : `${Math.floor(seconds / 60)} min${seconds % 60 ? ` ${seconds % 60} s` : ''}`;
export const money = (usd: number) => `$${usd.toFixed(2)}`;
/** A group by date, or a day of the week strip. */
export const dayName = (date: string, today: string) =>
  date === today ? 'Today' : date === dayBefore(today) ? 'Yesterday' : shortDate(date);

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
    limits: limitsLine(limits) || 'None set',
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
