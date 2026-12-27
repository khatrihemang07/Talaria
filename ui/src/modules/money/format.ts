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
/** `Tuesday 3 November` */
export function dayName(d: string, year = false): string {
  const day = DAYS[new Date(`${d}T12:00:00`).getDay()];
  const name = `${day} ${Number(d.slice(8, 10))} ${monthName(d)}`;
  return year ? `${name} ${d.slice(0, 4)}` : name;
}
export const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;
