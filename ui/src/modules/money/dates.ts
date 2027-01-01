/**
 * The two ends of a period of one's own. An end is a year, with a month and a day if wanted: From
 * takes the first day of what was given and To the last, so "2026" to "2027" is two whole years.
 */
import { monthName } from './format';
import { monthEnd } from './view';

export type Given = { year: number; month?: number; day?: number };
export type End = 'from' | 'to';

export const NOT_A_DATE = 'Not a date. Try “may 2026”, “12/6/26” or “2027”.';

export const FIRST_YEAR = 2000;
export const LAST_YEAR = 2100;

const two = (n: number) => String(n).padStart(2, '0');
const monthOf = (year: number, month: number) => `${year}-${two(month)}`;
export const daysIn = (year: number, month: number) =>
  Number(monthEnd(monthOf(year, month)).slice(8));

export function dayOf({ year, month, day }: Given, end: End): string {
  const m = month ?? (end === 'from' ? 1 : 12);
  const d = day ?? (end === 'from' ? 1 : daysIn(year, m));
  return `${year}-${two(m)}-${two(d)}`;
}

/** The coarsest way of giving a day that an end already has. */
export function givenOf(day: string, end: End): Given {
  const [year, month, date] = day.split('-').map(Number) as [number, number, number];
  const whole = date === (end === 'from' ? 1 : daysIn(year, month));
  if (!whole) return { year, month, day: date };
  return month === (end === 'from' ? 1 : 12) ? { year } : { year, month };
}

/** `2027`, `May 2026` or `12 June 2026`. */
export function said({ year, month, day }: Given): string {
  if (!month) return String(year);
  const name = `${monthName(monthOf(year, month))} ${year}`;
  return day ? `${day} ${name}` : name;
}

const full = (day: string) => {
  const [year, month, date] = day.split('-').map(Number) as [number, number, number];
  return said({ year, month, day: date });
};

/** The days meant, in full. Either end may be missing. */
export function spanSaid(from: string, to: string): string {
  if (from && to) return `${full(from)} to ${full(to)}`;
  if (from) return `From ${full(from)}`;
  return to ? `Up to ${full(to)}` : '';
}

const NAMES = Array.from({ length: 12 }, (_, i) => monthName(monthOf(2000, i + 1)).toLowerCase());
/** A month by its name or the first three letters or more of it. */
const named = (word: string) =>
  word.length < 3 ? undefined : NAMES.findIndex((n) => n.startsWith(word)) + 1 || undefined;
/** Two digits are a year of this century. */
const yearOf = (digits: string) => Number(digits) + (digits.length === 2 ? 2000 : 0);

/** Each way of typing an end, and what its parts are: of numbers alone, day before month. */
const FORMS: [RegExp, (parts: string[], now: string) => Given | null][] = [
  [/^(\d{4})$/, ([year]) => good(Number(year))],
  [/^(\d{4})-(\d\d?)-(\d\d?)$/, ([y, m, d]) => good(Number(y), Number(m), Number(d))],
  [/^(\d\d?)\/(\d{4})$/, ([m, y]) => good(Number(y), Number(m))],
  [/^(\d\d?)[/.-](\d\d?)[/.-](\d{4}|\d\d)$/, ([d, m, y]) => good(yearOf(y!), Number(m), Number(d))],
  [/^([a-z]+)(?: (\d{4}))?$/, ([word, y], now) => inNamed(word!, y ?? now)],
  [
    /^(\d\d?) ([a-z]+)(?: (\d{4}|\d\d))?$/,
    ([d, word, y], now) => inNamed(word!, y ?? now, Number(d)),
  ],
  [
    /^([a-z]+) (\d\d?)(?: (\d{4}|\d\d))?$/,
    ([word, d, y], now) => inNamed(word!, y ?? now, Number(d)),
  ],
];
const inNamed = (word: string, year: string, day?: number) => {
  const month = named(word);
  return month ? good(yearOf(year), month, day) : null;
};

/** What a person may type, or nothing where it is no date. */
export function readEnd(text: string, today: string): Given | null {
  const typed = text
    .toLowerCase()
    .replaceAll(',', ' ')
    // `'26` is a year, which the bare number after a month's name is not; `5th` is 5.
    .replace(/['’](\d\d)\b/g, '20$1')
    .replace(/\b(\d\d?)(st|nd|rd|th)\b/g, '$1')
    .trim()
    .replace(/\s+/g, ' ');
  for (const [form, read] of FORMS) {
    const parts = form.exec(typed);
    if (parts) return read(parts.slice(1), today.slice(0, 4));
  }
  return null;
}

/** A day past its month's end is the last of it: 31 June is 30 June. */
function good(year: number, month?: number, day?: number): Given | null {
  if (year < FIRST_YEAR || year > LAST_YEAR) return null;
  if (month === undefined) return { year };
  if (month < 1 || month > 12) return null;
  if (day === undefined) return { year, month };
  if (day < 1 || day > 31) return null;
  return { year, month, day: Math.min(day, daysIn(year, month)) };
}

/** To before From: the one just changed wins, and the other moves to the same. */
export function settle(from: Given | null, to: Given | null, changed: End) {
  if (!from || !to || dayOf(from, 'from') <= dayOf(to, 'to')) return { from, to };
  const won = changed === 'from' ? from : to;
  return { from: won, to: won };
}
