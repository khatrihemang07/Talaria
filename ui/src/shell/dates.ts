const DAY = new Intl.DateTimeFormat('en-GB', {
  weekday: 'short',
  day: 'numeric',
  month: 'short',
  timeZone: 'UTC',
});
const LONG = new Intl.DateTimeFormat('en-GB', {
  weekday: 'long',
  day: 'numeric',
  month: 'long',
  timeZone: 'UTC',
});

const parts = (format: Intl.DateTimeFormat, iso: string) => {
  const date = new Date(`${iso}T00:00:00Z`);
  return Number.isNaN(date.getTime()) ? iso : format.format(date).replace(',', '');
};

/** "Tue 29 Dec" */
export const shortDate = (iso: string) => parts(DAY, iso);
/** "Saturday 26 December" */
export const longDate = (iso: string) => parts(LONG, iso);

const FULL = new Intl.DateTimeFormat('en-GB', {
  day: 'numeric',
  month: 'long',
  year: 'numeric',
  timeZone: 'UTC',
});
/** "26 December 2026" */
export const fullDate = (iso: string) => parts(FULL, iso);

export function localNow(now = new Date()) {
  const two = (n: number) => String(n).padStart(2, '0');
  return {
    date: `${now.getFullYear()}-${two(now.getMonth() + 1)}-${two(now.getDate())}`,
    time: `${two(now.getHours())}:${two(now.getMinutes())}`,
  };
}

/** The day before an ISO date. */
export const dayBefore = (iso: string) =>
  new Date(Date.parse(`${iso}T00:00:00Z`) - 86_400_000).toISOString().slice(0, 10);

/** A UTC moment on this device's clock: "today at 10:20", "yesterday at 18:05", "Tue 22 Dec". */
export function whenSeen(utc: string, now = new Date()): string {
  const moment = new Date(utc);
  if (Number.isNaN(moment.getTime())) return utc;
  const { date, time } = localNow(moment);
  const today = localNow(now).date;
  if (date === today) return `today at ${time}`;
  if (date === dayBefore(today)) return `yesterday at ${time}`;
  return shortDate(date);
}
