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
/**
 * An estimated amount, with "≈" straight before it, never on a line apart from it. A screen
 * reader is to hear "about" (`spoken`, or `Est.svelte` where it stands on the page).
 */
export const approx = (said: string, estimated = false) => (estimated ? `≈\u00a0${said}` : said);
export const spoken = (said: string) => said.replaceAll('≈\u00a0', 'about ');

/** What was held or owed, and whether it is estimated. */
type Amount = { amount: number; owed: boolean; workedOut?: boolean };
/** As a balance after a payment: what is owed is below nothing, with no word for it. */
export const signed = (b: Amount) => approx(rupees(b.owed ? -b.amount : b.amount), b.workedOut);
/** What was held or owed: less than nothing owed on a card is money in credit. */
export const balanceSaid = (b: Amount) =>
  approx(b.owed && b.amount < 0 ? `${rupees(-b.amount)} in credit` : rupees(b.amount), b.workedOut);
/** The same with the word for it: `₹100 owed`. */
export const owedSaid = (b: Amount) => `${balanceSaid(b)}${b.owed && b.amount >= 0 ? ' owed' : ''}`;
export const afterCardsSaid = (after: Amount) =>
  `After cards ${signed(after)}, with what they owe taken off`;
export const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;
