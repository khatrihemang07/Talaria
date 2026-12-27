/** How the looking and fetching is said. */
import { dayShort, plural } from './format';
import type { MoneyMail } from './types';

/** Only what is left: how many a sender has brought is its all-time total, not this look's. */
export function fetching(mail: MoneyMail): string {
  const left = mail.senders.filter((s) => s.state === 'on').reduce((n, s) => n + s.left, 0);
  return left ? `Fetching, ${plural(left, 'file')} left` : 'Looking for new statements';
}

export function lastLooked(mail: MoneyMail, today: string): string {
  if (!mail.checked) return 'Not looked yet';
  const day = mail.checked.slice(0, 10);
  const time = mail.checked.slice(11, 16);
  return day === today ? `Last looked at ${time}` : `Last looked ${dayShort(day)} at ${time}`;
}
