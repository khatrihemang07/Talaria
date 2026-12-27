/** What Auto Apply says about a job, in the user's words. */

import type { IconName } from '../../lib/design/icons';
import { dayBefore, fullDate, shortDate } from '../../shell/dates';
import { counted, dollars } from '../../shell/words';
import type {
  ApplyBasis,
  ApplyBusy,
  ApplyBusyWith,
  ApplyColumn,
  ApplyHeard,
  ApplyLimits,
  ApplyProfile,
  ApplyRow,
  ApplyStage,
  ApplyState,
  ApplyStop,
} from './types';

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
export const underTitle = (row: { company: string; number: string; tail: string }) =>
  row.company || (row.number ? `job ${row.number}` : row.tail);

export const STATES: Record<ApplyState, string> = {
  ready: 'Ready',
  queued: 'Queued',
  running: 'Applying now',
  applied: 'Applied',
  stopped: 'Stopped',
};

type Tone = 'ok' | 'ask' | 'bad' | 'plain';

/** Everything said and drawn about a reason to stop, in one place. */
type Stop = {
  /** The heading over a job that stopped for it. */
  title: string;
  /** The State column's few words. */
  short: string;
  icon: IconName;
  /** `ask` waits for the user, `bad` went wrong, `plain` is over. */
  tone: Exclude<Tone, 'ok'>;
  /** A waiting row's one button. */
  act?: string;
};

const stop = (
  title: string,
  short: string,
  icon: IconName,
  tone: Stop['tone'],
  act?: string,
): Stop => ({ title, short, icon, tone, ...(act ? { act } : {}) });

export const STOPS: Record<ApplyStop, Stop> = {
  questions: stop('It needs your answers', 'Needs answers', 'question', 'ask', 'Answer'),
  review: stop('Filled and ready to send', 'Review', 'eye', 'ask', 'Review'),
  captcha: stop('The site wants to check it is you', 'Captcha', 'shield', 'ask', 'Open page'),
  code: stop('The site sent you a code or link by mail', 'Code', 'mail', 'ask', 'Get the code'),
  unclear: stop('Did it go through?', 'Not confirmed', 'warn', 'bad', 'Check'),
  stuck: stop('It could not get through', 'Stuck', 'warn', 'bad', 'Tell it'),
  pick: stop('Which of these should it apply to?', 'Needs a choice', 'fork', 'ask', 'Choose'),
  trouble: stop('Something got in the way', 'Trouble', 'warn', 'bad', 'Look'),
  closed: stop('The posting is closed', 'Closed', 'ban', 'plain'),
  no_way: stop('There is no way to apply here', 'No way to apply', 'ban', 'plain'),
  not_eligible: stop('The posting rules you out', 'Ruled out', 'ban', 'plain'),
  company_limit: stop(
    'The company takes no more applications for now',
    'Company limit',
    'ban',
    'plain',
  ),
  already_applied: stop(
    'The company says you have already applied',
    'Already applied',
    'copy',
    'plain',
  ),
  not_applying: stop('You are not applying', 'Not applying', 'ban', 'plain'),
};

/** What a job's mails say of it. An offer asks for an answer, so it is said as what asks. */
export const HEARD: Record<ApplyHeard, Mark & { means: string }> = {
  received: {
    label: 'Received',
    tone: 'ok',
    icon: 'check',
    means: 'They wrote to say it arrived.',
  },
  asks: {
    label: 'Asks you',
    tone: 'ask',
    icon: 'clock',
    means: 'It waits under Needs you until you press Done.',
  },
  offer: {
    label: 'Asks you',
    tone: 'ask',
    icon: 'clock',
    means: 'It waits under Needs you until you press Done.',
  },
  interview: {
    label: 'Interview',
    tone: 'ok',
    icon: 'eye',
    means: 'They asked to talk. The mail has the details.',
  },
  rejected: { label: 'Rejected', tone: 'plain', icon: 'ban', means: 'They wrote to say no.' },
};

/** Applied, or stopped for good: there is nothing left to drop. */
export const isOver = (row: ApplyRow) =>
  row.state === 'applied' || row.stage === 'applied' || row.stage === 'over';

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

export type Mark = { label: string; tone: Tone; icon: IconName };

export function markOf(row: ApplyRow): Mark {
  if (row.again) return { label: 'Stopped by you', tone: 'plain', icon: 'pause' };
  if (row.stop) {
    const { short, tone, icon } = STOPS[row.stop];
    return { label: short, tone, icon };
  }
  if (row.heard) {
    const { label, tone, icon } = HEARD[row.heard];
    return { label, tone, icon };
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
  if (column === 'state') {
    if (key === 'stopped_by_you') return 'Stopped by you';
    return (
      STOPS[key as ApplyStop]?.short ??
      HEARD[key as ApplyHeard]?.label ??
      STATES[key as ApplyState] ??
      key
    );
  }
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
/** A fact as it is read: a page's own data gives dates as 2026-10-15 and kinds as "full time". */
export const notedValue = (value: string) =>
  /^\d{4}-\d\d-\d\d$/.test(value)
    ? fullDate(value)
    : value.charAt(0).toUpperCase() + value.slice(1);
const capital = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);
const bare = (text: string) =>
  text
    .toLowerCase()
    .replace(/[^\p{L}\p{N}]+/gu, ' ')
    .trim();
/** Whether a sentence says no more than what stands beside it. */
export const repeats = (sentence: string, beside: string) => bare(beside).includes(bare(sentence));
/** The facts, each with its sentence only where that adds something and was not given before. */
export function quoted<T extends { value: string; quote: string | null }>(facts: T[]): T[] {
  const given = new Set<string>();
  return facts.map((fact) => {
    const { quote } = fact;
    if (!quote || repeats(quote, fact.value) || given.has(quote)) return { ...fact, quote: null };
    given.add(quote);
    return fact;
  });
}

/** "1:20" since an attempt began. */
export const clock = (seconds: number) =>
  `${Math.floor(seconds / 60)}:${String(Math.floor(seconds % 60)).padStart(2, '0')}`;
/** "45 s", "2 min 5 s". */
export const lasted = (seconds: number) =>
  seconds < 60
    ? `${seconds} s`
    : `${Math.floor(seconds / 60)} min${seconds % 60 ? ` ${seconds % 60} s` : ''}`;
export const money = (usd: number) => capital(dollars(usd));
/** What a running attempt has cost: an estimate until the bill is there. */
export const moneySoFar = (usd: number) => (usd < 0.01 ? money(usd) : `About ${dollars(usd)}`);

const BUSY: Record<ApplyBusyWith, string> = {
  thinking: 'Thinking',
  page: 'Waiting for the page',
  mail: 'Waiting for a mail',
  reading: 'Reading the posting',
  resume: 'Resume is writing',
};
/** A silence in words, once it is long enough to be wondered about. */
export const busyLine = (busy: ApplyBusy | null) =>
  busy && busy.seconds >= 5 ? `${BUSY[busy.what]}, ${lasted(busy.seconds)}` : '';
/** A group by date, or a day of the week strip. */
export const dayName = (date: string, today: string) =>
  date === today ? 'Today' : date === dayBefore(today) ? 'Yesterday' : shortDate(date);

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
