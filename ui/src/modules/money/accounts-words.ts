/** What Accounts and an account's page say and draw of what was held and owed. */
import type { IconName } from '../../lib/design/icons';
import { runs, type Spot } from './chart-line';
import { approx, dayBrief, names, plural, rupees } from './format';
import type { MoneyAccountKind, MoneyHolding, MoneyMember } from './types';

export const KIND_ICON: Record<MoneyAccountKind, IconName> = {
  bank: 'bank',
  card: 'card',
  loan: 'house',
};
export const KIND_WORD: Record<MoneyAccountKind, string> = {
  bank: 'Bank account',
  card: 'Card',
  loan: 'Loan',
};
const MANY: Record<MoneyAccountKind, string> = { bank: 'account', card: 'card', loan: 'loan' };

/** As a figure: what is owed has a minus, and less than nothing owed is money in credit. */
export function figure(b: { amount: number; owed: boolean; workedOut?: boolean }): string {
  const said = !b.owed
    ? rupees(b.amount)
    : b.amount < 0
      ? `${rupees(-b.amount)} in credit`
      : rupees(-b.amount);
  return approx(said, b.workedOut);
}

export const ending = (m: { ending: string | null }) => (m.ending ? `·· ${m.ending}` : '');

/** Under a row's name: the last digits, or how many are grouped and on how many bills. */
export function holds(h: MoneyHolding): string {
  const all = [...h.accounts, ...h.older];
  if (!h.group) return all[0] ? ending(all[0]) : '';
  const bills = h.kind === 'card' && h.lines.length ? `, ${plural(h.lines.length, 'bill')}` : '';
  return `${plural(all.length, MANY[h.kind])}${bills}`;
}

/** How far the statements behind an amount go, where that is short of the day asked for. */
export function since(h: MoneyHolding, today: string): string {
  if ([...h.accounts, ...h.older].every((m) => !m.to)) return 'No statement yet';
  return h.asOf ? `Statements up to ${dayBrief(h.asOf, today)}` : '';
}

/** What is missing from the statements, said of which account where there are several. */
export function gaps(h: MoneyHolding): string[] {
  const said = (m: MoneyMember) => (h.group ? `${m.name}: ${m.gap}` : m.gap!);
  return [...h.accounts, ...h.older].filter((m) => m.gap).map(said);
}

export const SPARK = { width: 104, height: 30 };
/** A row's small line, on its own scale: its shape is what it says. */
export function sparkLines(course: (number | null)[]): { d: string; dash: boolean }[] {
  const known = course.filter((a): a is number => a !== null);
  const low = Math.min(...known);
  const range = Math.max(...known) - low;
  const step = (SPARK.width - 4) / Math.max(1, course.length - 1);
  const spots: Spot[] = course.map((a, i) => {
    if (a === null) return null;
    const up = range ? (a - low) / range : 0.5;
    return { x: 2 + step * i, y: SPARK.height - 3 - (SPARK.height - 6) * up, dash: false };
  });
  return runs(spots);
}

/** "Harbour Card and Harbour Travel Card" */
export const sharing = (others: string[]) => `on the bill it shares with ${names(others)}`;
