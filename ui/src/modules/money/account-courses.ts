/** What "Balance of each account" says and draws of the engine's figures. */
import { runs, type Spot, sparkSpots } from './chart-line';
import { aboutRupees, owedSaid, rupees } from './format';
import type { MoneyAccountKind, MoneyAnalysis } from './types';

export const SPARK = { width: 96, height: 28 };

export type AccountCourse = {
  /** As the chart's account is chosen: nothing for Net balance. */
  of: string;
  name: string;
  kind: MoneyAccountKind | 'net';
  /** The last digits, and "one bill" where cards share one. */
  ends: string;
  /** At the end of the period. */
  amount: string;
  /** How far from the first known amount, without the day it is measured from. */
  change: string;
  /** The first day an amount is known for. */
  since: string;
  /** Long silent, and so listed apart. */
  old: boolean;
  /** The day the last amount is of, where that is before the period's end. */
  asOf: string | null;
  spots: Spot[];
  lines: ReturnType<typeof runs>;
};

export const movedSaid = (change: number) =>
  Math.abs(change) < 100_00
    ? 'about the same'
    : `${aboutRupees(Math.abs(change))} ${change > 0 ? 'more' : 'less'}`;

type Of = Pick<AccountCourse, 'of' | 'name' | 'kind' | 'ends' | 'asOf' | 'old'>;

/** None where no amount of it is known. */
function course(
  what: Of,
  days: string[],
  amounts: (number | null)[],
  part: boolean[],
): AccountCourse | null {
  const known = amounts.flatMap((a, i) => (a === null ? [] : [i]));
  if (!known.length) return null;
  const first = amounts[known[0]!]!;
  const last = amounts[known.at(-1)!]!;
  // A line stands on nothing, or on its lowest where it goes below that.
  const floor = Math.min(0, ...known.map((i) => amounts[i]!));
  const spots: Spot[] = sparkSpots(
    amounts.map((a) => (a ?? floor) - floor),
    part,
    SPARK.width,
    SPARK.height,
  ).map((s, i) => (amounts[i] === null ? null : s));
  const owed = what.kind === 'card' || what.kind === 'loan';
  return {
    ...what,
    amount: owed ? owedSaid({ amount: last, owed }) : rupees(last),
    change: known.length < 2 ? '' : movedSaid(last - first),
    since: days[known[0]!]!,
    spots,
    lines: runs(spots),
  };
}

/** Net balance first, then each account in the engine's order: banks, cards, loans. */
export function courses({ net, accounts }: Pick<MoneyAnalysis, 'net' | 'accounts'>) {
  const days = net.map((p) => p.day);
  return [
    course(
      { of: '', name: 'Net balance', kind: 'net', ends: '', asOf: null, old: false },
      days,
      net.map((p) => p.amount),
      net.map((p) => p.incomplete),
    ),
    ...accounts.map((a) => {
      const endings = a.endings.flatMap((e) => (e ? [`·· ${e}`] : [])).join(' and ');
      const ends = [endings, a.endings.length > 1 ? 'one bill' : ''].filter(Boolean).join(', ');
      // Past the day it is known for, an amount is only carried forward.
      const part = days.map((d) => !!a.asOf && d > a.asOf);
      const what = { of: a.id, name: a.name, kind: a.kind, ends, asOf: a.asOf, old: a.old };
      return course(what, days, a.amounts, part);
    }),
  ].filter((c) => c !== null);
}
