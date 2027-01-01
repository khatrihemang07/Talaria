/** How the senders, and the looking and fetching, are said. */
import { backSaid } from './back';
import { dayBrief, plural } from './format';
import type { MoneyMail, MoneyMailSearched, MoneySender } from './types';

/** Never sent a file: there is nothing to fetch, so nothing to decide. */
export const linksOnly = (s: MoneySender) => s.state === 'new' && s.withoutFile >= s.mails;

/** Only what is left: how many a sender has brought is its all-time total, not this look's. */
export function fetching(mail: MoneyMail): string {
  const left = mail.senders.filter((s) => s.state === 'on').reduce((n, s) => n + s.left, 0);
  return left ? `Fetching, ${plural(left, 'file')} left` : 'Looking for new statements';
}

/** What the check under way says of itself. */
export function runSaid(mail: MoneyMail): string {
  return mail.run?.of ? `Checking sender ${mail.run.at} of ${mail.run.of}` : fetching(mail);
}

/** `41 s`, or `2 min 30 s`. */
export function duration(seconds: number): string {
  const min = Math.floor(seconds / 60);
  const s = seconds % 60;
  return min ? `${min} min${s ? ` ${s} s` : ''}` : `${s} s`;
}

/** When a run began, by this device's clock, in milliseconds. */
export type Began = { started: string; at: number };

/**
 * From when a run is counted. The engine says whole seconds, and its answer takes a moment, so each
 * answer alone would put it a little late: the earliest stands, unless the run has stood still.
 */
export function began(
  before: Began | null,
  run: { started: string; seconds: number },
  answered: number,
): Began {
  const at = answered - run.seconds * 1000;
  const same = before?.started === run.started && at >= before.at && at - before.at < 2000;
  return same ? before : { started: run.started, at };
}

/** The whole seconds since. */
export const elapsed = (since: number, now: number) =>
  Math.max(0, Math.floor((now - since) / 1000));

/** `today 15:37`, or `26 Dec 15:37`. */
export const whenSaid = (at: string, today: string) =>
  `${at.slice(0, 10) === today ? 'today' : dayBrief(at.slice(0, 10), today)} ${at.slice(11, 16)}`;

export function idleSaid(mail: MoneyMail, today: string): string {
  if (!mail.checked)
    return mail.senders.some((s) => s.state === 'on')
      ? 'Not checked yet'
      : 'No senders approved yet';
  const said = [`Last checked ${whenSaid(mail.checked, today)}`];
  if (mail.last) {
    const { seconds, statements } = mail.last;
    said.push(`took ${duration(seconds)}`);
    said.push(statements ? plural(statements, 'new statement') : 'no new statements');
  }
  return said.join(' · ');
}

/** How the last full search ended. */
export function searchedSaid({ at, found, late }: MoneyMailSearched, today: string): string {
  const said = [`Last searched ${whenSaid(at, today)}`];
  if (late) said.push('ran out of time');
  said.push(found ? plural(found, 'new sender') : 'no new senders');
  return said.join(' · ');
}

/** The second line of a sender's row. */
export function lastSaid(s: MoneySender, today: string): string {
  const day = s.latest ?? s.to;
  if (linksOnly(s)) return `${day ? `Last mail ${dayBrief(day, today)}` : 'No mail'} · links only`;
  const last = day ? `Last statement ${dayBrief(day, today)}` : 'No statement yet';
  return s.state === 'on' ? `${last} · ${backSaid(s.back)}` : last;
}
