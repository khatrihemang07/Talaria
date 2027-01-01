/** What Analysis says in words: its period, and how it changed. */
import { spanSaid as daysSaid } from './dates';
import { aboutRupees, approx, monthFull, monthName, shortMonth } from './format';
import type { MoneyPeriodKind, MoneySpan } from './types';
import { monthEnd } from './view';

export const KINDS: { value: MoneyPeriodKind; label: string }[] = [
  { value: 'this_month', label: 'This month' },
  { value: 'last_month', label: 'Last month' },
  { value: 'three', label: 'Last 3 months' },
  { value: 'six', label: 'Last 6 months' },
  { value: 'twelve', label: 'Last year' },
  { value: 'custom', label: 'Custom' },
];

const whole = (span: MoneySpan) =>
  span.from.endsWith('-01') && span.to === monthEnd(span.to.slice(0, 7));

/** `June to November 2026`, or days where it does not run from a month's first to another's last. */
export function spanSaid({ from, to }: MoneySpan, short = false): string {
  const month = short ? shortMonth : monthName;
  const sameYear = from.slice(0, 4) === to.slice(0, 4);
  if (from === to) return `${Number(to.slice(8))} ${shortMonth(to)} ${to.slice(0, 4)}`;
  if (!whole({ from, to })) {
    const day = (d: string) => `${Number(d.slice(8))} ${shortMonth(d)}`;
    return `${day(from)}${sameYear ? '' : ` ${from.slice(0, 4)}`} to ${day(to)} ${to.slice(0, 4)}`;
  }
  const end = `${month(to)} ${to.slice(0, 4)}`;
  if (from.slice(0, 7) === to.slice(0, 7)) return short ? end : monthFull(from);
  return `${month(from)}${sameYear ? '' : ` ${from.slice(0, 4)}`} to ${end}`;
}

/**
 * What stands between the arrows. A period that runs up to today says so: `December 2026, so far`,
 * or `June to 26 December 2026`. Days of the user's own are said in full.
 */
export function periodSaid(
  kind: MoneyPeriodKind,
  span: MoneySpan,
  today: string,
  short = false,
): string {
  const { from, to } = span;
  if (kind === 'custom') return daysSaid(from, to);
  if (to !== today || !from.endsWith('-01') || whole(span)) return spanSaid(span, short);
  const month = short ? shortMonth : monthName;
  const year = to.slice(0, 4);
  if (from.slice(0, 7) === to.slice(0, 7)) return `${month(to)} ${year}, so far`;
  const first = `${month(from)}${from.startsWith(year) ? '' : ` ${from.slice(0, 4)}`}`;
  return `${first} to ${Number(to.slice(8))} ${month(to)} ${year}`;
}

/** Less than this from what it is compared with is about the same. */
const SAME = 500_00;
export function changeSaid(change: number): string {
  if (Math.abs(change) < SAME) return 'About the same as before';
  return `${aboutRupees(Math.abs(change))} ${change > 0 ? 'more' : 'less'} than before`;
}
/** The same of one category, in a column of its own. Against a usual month it is `as usual`. */
export function categoryChange(change: number, usual: boolean): string {
  if (Math.abs(change) < SAME) return usual ? 'as usual' : 'about the same';
  return `${aboutRupees(Math.abs(change))} ${change > 0 ? 'more' : 'less'}`;
}

/** How far a balance moved, with what it is measured from, such as "31 May". */
export function movedSince(change: number, from: string, estimated = false): string {
  if (Math.abs(change) < 100_00) return `about the same as on ${from}`;
  const by = approx(aboutRupees(Math.abs(change)), estimated);
  return `${by} ${change > 0 ? 'more' : 'less'} than on ${from}`;
}

/** The days of a month that a period takes only part of, `5 to 30 June`; else nothing. */
export function partSaid(month: string, span: MoneySpan): string | null {
  const first =
    span.from > `${month}-01` && span.from.startsWith(month) ? span.from : `${month}-01`;
  const end = monthEnd(month);
  const last = span.to < end && span.to.startsWith(month) ? span.to : end;
  if (first === `${month}-01` && last === end) return null;
  const from = Number(first.slice(8));
  const to = Number(last.slice(8));
  return `${from === to ? from : `${from} to ${to}`} ${monthName(month)}`;
}
