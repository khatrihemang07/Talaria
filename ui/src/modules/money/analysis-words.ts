/** What Analysis says in words: its period, its changes and where what was left over went. */
import { aboutRupees, monthFull, monthName, rupees, shortMonth } from './format';
import type { MoneyFlow, MoneyPeriodKind, MoneySpan } from './types';
import { monthEnd } from './view';

export const KINDS: { value: MoneyPeriodKind; label: string }[] = [
  { value: 'three', label: '3 months' },
  { value: 'six', label: '6 months' },
  { value: 'twelve', label: '12 months' },
  { value: 'year', label: 'Financial year' },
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

/** What stands between the arrows. A financial year is named by both its years. */
export function periodSaid(kind: MoneyPeriodKind, span: MoneySpan, short = false): string {
  if (kind !== 'year') return spanSaid(span, short);
  // January to March belong to the year that began the April before.
  const first = Number(span.from.slice(0, 4)) - (Number(span.from.slice(5, 7)) < 4 ? 1 : 0);
  const month = short ? shortMonth : monthName;
  return `${first}–${String(first + 1).slice(2)}, ${month(span.from)} to ${month(span.to)}`;
}

/** Less than this from the period before is about the same. */
const SAME = 500_00;
export function changeSaid(change: number): string {
  if (Math.abs(change) < SAME) return 'About the same as before';
  return `${aboutRupees(Math.abs(change))} ${change > 0 ? 'more' : 'less'} than before`;
}
/** The same of one category, in a column of its own. */
export function categoryChange(change: number): string {
  if (Math.abs(change) < SAME) return 'about the same';
  return `${aboutRupees(Math.abs(change))} ${change > 0 ? 'more' : 'less'}`;
}

/** Where what was left over went: into investments, or staying in the bank. */
export function splitSaid(t: MoneyFlow): string {
  if (!t.moneyIn && !t.spent && !t.beside && !t.aside) return 'No money moved in this period.';
  const { left, aside, stayed } = t;
  const bank =
    stayed < 0
      ? `the bank went down by ${rupees(-stayed)}`
      : stayed > 0
        ? `the bank went up by ${rupees(stayed)}`
        : 'the bank did not change';
  if (aside < 0) {
    const back = `${rupees(-aside)} came back out of what was set aside`;
    if (left < 0) return `${rupees(-left)} more went out than came in. ${back}, so ${bank}.`;
    return `${rupees(left)} was left over and ${back}, so ${bank}.`;
  }
  if (left < 0) {
    const short = `${rupees(-left)} more went out than came in.`;
    return aside ? `${short} ${rupees(aside)} was still set aside, so ${bank}.` : short;
  }
  if (!aside)
    return left
      ? `All of the ${rupees(left)} left over stayed in the bank.`
      : 'As much went out as came in.';
  if (!left)
    return `${rupees(aside)} was set aside with nothing left over, so the bank went down by that.`;
  if (stayed < 0)
    return `${rupees(aside)} was set aside, ${rupees(-stayed)} more than was left over, so the bank went down by that.`;
  if (!stayed) return `All of the ${rupees(left)} left over was set aside.`;
  return `Of ${rupees(left)} left over, ${rupees(aside)} was set aside and ${rupees(stayed)} stayed in the bank.`;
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
