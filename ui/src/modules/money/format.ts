/** Amounts are paise, written the Indian way. Every amount on screen comes through here. */
const whole = new Intl.NumberFormat('en-IN', { maximumFractionDigits: 0 });
const exact = new Intl.NumberFormat('en-IN', {
  minimumFractionDigits: 2,
  maximumFractionDigits: 2,
});

/** `full` shows paise always, as a detail does; a list shows them only where there are some. */
export function rupees(paise: number, full = false): string {
  const size = Math.abs(paise);
  const text = (full || size % 100 ? exact : whole).format(size / 100);
  return `${paise < 0 ? '−' : ''}₹${text}`;
}

/** An average, or how far from one: its paise say nothing. */
export const aboutRupees = (paise: number) => rupees(Math.round(paise / 100) * 100);

const MONTHS = [
  'January',
  'February',
  'March',
  'April',
  'May',
  'June',
  'July',
  'August',
  'September',
  'October',
  'November',
  'December',
];
const DAYS = ['Sunday', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday'];

export const monthName = (m: string) => MONTHS[Number(m.slice(5, 7)) - 1] ?? m;
export const shortMonth = (m: string) => monthName(m).slice(0, 3);
export const monthFull = (m: string) => `${monthName(m)} ${m.slice(0, 4)}`;
/** `3 Nov` */
export const dayShort = (d: string) => `${Number(d.slice(8, 10))} ${shortMonth(d)}`;
/** The year of a day, where it is another than today's. */
const yearOf = (d: string, today: string) =>
  d.slice(0, 4) === today.slice(0, 4) ? '' : ` ${d.slice(0, 4)}`;
/** `3 Nov`, or `3 Nov 2025` seen from another year. */
export const dayBrief = (d: string, today: string) => `${dayShort(d)}${yearOf(d, today)}`;
/** `30 November`, or `30 November 2025` seen from another year. */
export const dayLong = (d: string, today: string) =>
  `${Number(d.slice(8, 10))} ${monthName(d)}${yearOf(d, today)}`;
/** `Tuesday 3 November` */
export function dayName(d: string, year = false): string {
  const day = DAYS[new Date(`${d}T12:00:00`).getDay()];
  const name = `${day} ${Number(d.slice(8, 10))} ${monthName(d)}`;
  return year ? `${name} ${d.slice(0, 4)}` : name;
}
/** A few names in full, and many cut short. */
export function names(all: string[]): string {
  if (all.length > 3) return `${all.slice(0, 2).join(', ')} and ${all.length - 2} more`;
  return all.length > 1 ? `${all.slice(0, -1).join(', ')} and ${all.at(-1)}` : (all[0] ?? '');
}
/** What was held or owed: less than nothing owed on a card is money in credit. */
export const balanceSaid = (b: { amount: number; owed: boolean }) =>
  b.owed && b.amount < 0 ? `${rupees(-b.amount)} in credit` : rupees(b.amount);
/** The same with the word for it: `₹100 owed`. */
export const owedSaid = (b: { amount: number; owed: boolean }) =>
  `${balanceSaid(b)}${b.owed && b.amount >= 0 ? ' owed' : ''}`;
export const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

/**
 * A month's list adds up to more than was spent, having its loans and investments too. This tells
 * the sum apart, naming only what is there, from the engine's figures for that month. Nothing where
 * all of it was spent, where more came back than was spent, or where those figures do not come to
 * the list's sum.
 */
export function besideSaid(
  out: number,
  month: { spent: number; beside: { category: string; amount: number }[] },
  categories: { id: string; name: string }[],
): string {
  const there = month.beside.filter((s) => s.amount > 0);
  const beside = there.reduce((sum, s) => sum + s.amount, 0);
  if (!there.length || month.spent < 0 || month.spent + beside !== out) return '';
  // The two that come with Talaria read as words of the sentence; a name of the user's stays.
  const called = there.map((s) => {
    const name = categories.find((c) => c.id === s.category)?.name ?? s.category;
    return name === 'Loans' || name === 'Investments' ? name.toLowerCase() : name;
  });
  const spent = month.spent > 0 ? `${rupees(month.spent)} spent, ` : '';
  return `${spent}${rupees(beside)} ${names(called)}`;
}
