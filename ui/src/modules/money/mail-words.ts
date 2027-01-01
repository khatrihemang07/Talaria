/** How the senders, and the looking and fetching, are said. */
import { backSaid } from './back';
import { dayBrief, plural } from './format';
import type { MoneyMail, MoneySender } from './types';

/** `mail`, with what a run says of itself. */
export type Mail = Omit<MoneyMail, 'busy' | 'senders'> & {
  /** `newcomers`: only new senders are being searched for, so a check can still be asked. */
  busy: MoneyMail['busy'] | 'newcomers';
  run?: { at: number; of: number; started: string } | null;
  last?: { seconds: number; statements: number } | null;
  senders: (MoneySender & { latest?: string | null })[];
};
export type Sender = Mail['senders'][number];

/** Never sent a file: there is nothing to fetch, so nothing to decide. */
export const linksOnly = (s: Sender) => s.state === 'new' && s.withoutFile >= s.mails;

/** Only what is left: how many a sender has brought is its all-time total, not this look's. */
export function fetching(mail: Pick<Mail, 'senders'>): string {
  const left = mail.senders.filter((s) => s.state === 'on').reduce((n, s) => n + s.left, 0);
  return left ? `Fetching, ${plural(left, 'file')} left` : 'Looking for new statements';
}

export function runSaid(mail: Mail): string {
  if (mail.busy !== 'fetching') return 'Searching your mail for new senders';
  return mail.run ? `Checking sender ${mail.run.at} of ${mail.run.of}` : fetching(mail);
}

/** `41 s`, or `2 min 30 s`. */
export function duration(seconds: number): string {
  const min = Math.floor(seconds / 60);
  const s = seconds % 60;
  return min ? `${min} min${s ? ` ${s} s` : ''}` : `${s} s`;
}

// The engine's `started` is to the minute and in its own zone, so time is counted on this device,
// from when the run was first seen here. Kept outside the screen, which may be left and come back.
let seen: { of: string; at: number } | null = null;
export function startOf(run: string | null, now: number): number {
  if (run === null) seen = null;
  else if (seen?.of !== run) seen = { of: run, at: now };
  return seen?.at ?? now;
}

/** `today 15:37`, or `26 Dec 15:37`. */
export const whenSaid = (at: string, today: string) =>
  `${at.slice(0, 10) === today ? 'today' : dayBrief(at.slice(0, 10), today)} ${at.slice(11, 16)}`;

export function idleSaid(mail: Mail, today: string): string {
  if (!mail.checked) return 'Not checked yet';
  const said = [`Last checked ${whenSaid(mail.checked, today)}`];
  if (mail.last) {
    const { seconds, statements } = mail.last;
    said.push(`took ${duration(seconds)}`);
    said.push(statements ? plural(statements, 'new statement') : 'no new statements');
  }
  return said.join(' · ');
}

/** The second line of a sender's row. */
export function lastSaid(s: Sender, today: string): string {
  const day = s.latest ?? s.to;
  if (linksOnly(s)) return `${day ? `Last mail ${dayBrief(day, today)}` : 'No mail'} · links only`;
  const last = day ? `Last statement ${dayBrief(day, today)}` : 'No statement yet';
  return s.state === 'on' ? `${last} · ${backSaid(s.back)}` : last;
}
