/** How the looking and fetching is said. */
import { dayShort } from './format';
import type { MoneyMail } from './types';

export function fetching(mail: MoneyMail): string {
  const on = mail.senders.filter((s) => s.state === 'on');
  const done = on.reduce((n, s) => n + s.fetched, 0);
  const left = on.reduce((n, s) => n + s.left, 0);
  return left ? `Fetching ${done + 1} of ${done + left}` : 'Looking for new statements';
}

export function lastLooked(mail: MoneyMail, today: string): string {
  if (!mail.checked) return 'Not looked yet';
  const day = mail.checked.slice(0, 10);
  const time = mail.checked.slice(11, 16);
  return day === today ? `Last looked at ${time}` : `Last looked ${dayShort(day)} at ${time}`;
}
