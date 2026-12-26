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

export function localNow(now = new Date()) {
  const two = (n: number) => String(n).padStart(2, '0');
  return {
    date: `${now.getFullYear()}-${two(now.getMonth() + 1)}-${two(now.getDate())}`,
    time: `${two(now.getHours())}:${two(now.getMinutes())}`,
  };
}
