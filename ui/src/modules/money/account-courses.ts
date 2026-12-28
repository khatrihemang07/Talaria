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
  /** The last digits, shown and as they are read out. */
  ends: string;
  spoken: string;
  /** At the end of the period. */
  amount: string;
  /** How far from the first known amount. None where only one is known. */
  moved: number | null;
  /** The first day an amount is known for. */
  since: string;
  /** Long silent, and so listed apart. */
  old: boolean;
  /** The day the last amount is of, where that is before the period's end. */
  asOf: string | null;
  spots: Spot[];
  lines: ReturnType<typeof runs>;
};

const still = (change: number) => Math.abs(change) < 100_00;
export const movedSaid = (change: number) =>
  still(change)
    ? 'about the same'
    : `${aboutRupees(Math.abs(change))} ${change > 0 ? 'more' : 'less'}`;
/** The same with what it is measured from, such as "31 May". */
export const movedSince = (change: number, from: string) =>
  `${movedSaid(change)} ${still(change) ? 'as' : 'than'} on ${from}`;

type Of = Pick<AccountCourse, 'of' | 'name' | 'kind' | 'ends' | 'spoken' | 'asOf' | 'old'>;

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
    moved: known.length < 2 ? null : last - first,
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
      { of: '', name: 'Net balance', kind: 'net', ends: '', spoken: '', asOf: null, old: false },
      days,
      net.map((p) => p.amount),
      net.map((p) => p.incomplete),
    ),
    ...accounts.map((a) => {
      const digits = a.endings.filter((e) => e !== null);
      // Kept on one line, or the dots stand alone at the end of a narrow one.
      const ends = digits.map((e) => `··\u00a0${e}`).join(' and ');
      const spoken = digits.length ? `ending ${digits.join(' and ')}` : '';
      // Past the day it is known for, an amount is only carried forward.
      const part = days.map((d) => !!a.asOf && d > a.asOf);
      const what = { of: a.id, name: a.name, kind: a.kind, ends, spoken, asOf: a.asOf, old: a.old };
      return course(what, days, a.amounts, part);
    }),
  ].filter((c) => c !== null);
}
