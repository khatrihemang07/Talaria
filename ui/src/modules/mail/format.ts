/** How what the engine says of a mail is put on screen. All of it is text from strangers. */
import { localNow, shortDate } from '../../shell/dates';
import type { Item } from './adapter';
import { mailWhen } from './words';

/** A row's time: a clock today, Yesterday, the weekday this week, else the day. */
export function rowWhen(at: string, today: string): string {
  const days = daysUntil(at, today);
  if (days < -1 && days > -7) {
    return new Date(at).toLocaleDateString('en-GB', { weekday: 'short' });
  }
  return mailWhen(at, new Date(`${today}T12:00`));
}

/** Days from `today` to the day of `at`; past days are negative. */
export function daysUntil(at: string, today: string): number {
  const of = (day: string) => Date.parse(`${day.slice(0, 10)}T00:00:00Z`);
  return Math.round((of(at) - of(today)) / 86_400_000);
}

/**
 * How pressing what is asked is. Red is only for what is wrong, or due within a day; something on
 * its way is calm good news.
 */
export function dueTone(
  item: Pick<Item, 'need'> & { place?: string | null },
  today: string,
): 'bad' | 'soon' | 'good' | 'calm' {
  const need = item.need;
  if (!need) return 'calm';
  if (/failed|declined|overdue|expired/i.test(need.say) || item.place === 'accounts/signins')
    return 'bad';
  if (/\b(arriv|deliver)/i.test(need.say) || item.place === 'shopping/arriving') return 'good';
  const days = need.by ? daysUntil(need.by, today) : null;
  if (days === null) return 'calm';
  if (days <= 1) return 'bad';
  return days <= 3 && (need.why === 'job' || need.why === 'money') ? 'soon' : 'calm';
}

/** How a thing stands, from the word the engine has for it. */
export function stateTone(item: Pick<Item, 'state' | 'need'>): 'ok' | 'wait' | 'bad' | 'none' {
  const state = item.state.toLowerCase();
  if (/reject|not shortlisted|failed|cancel|declined|closed/.test(state)) return 'bad';
  if (item.need) return 'wait';
  if (/offer|delivered|paid|accepted|selected/.test(state)) return 'ok';
  return 'none';
}

/** What is asked is done by opening it: a test to take, a form to fill. */
export const opens = (item: Pick<Item, 'need' | 'headline'>) =>
  item.need?.why === 'job' &&
  /\b(test|assessment|assignment|exercise|form)\b/i.test(`${item.need.say} ${item.headline}`);

export const capital = (word: string) => word.charAt(0).toUpperCase() + word.slice(1);

const bare = (text: string) =>
  text
    .toLowerCase()
    .replace(/[^\p{L}\p{N}]+/gu, ' ')
    .trim();

/** Whether `text` says nothing that `others` do not say already. */
export function says(text: string, others: string[]): boolean {
  const mine = ` ${bare(text)} `;
  return !mine.trim() || others.some((other) => ` ${bare(other)} `.includes(mine));
}

/** The summary without the sentences that repeat the large fact or the detail. */
export function without(summary: string, shown: string[]): string {
  return summary
    .split(/(?<=[.!?])\s+/)
    .filter((sentence) => !says(sentence, shown))
    .join(' ');
}

/** The facts worth a line of their own. A code is shown only from the item's `code`. */
export function factsOf(facts: [string, string][], shown: string[], most = 4): [string, string][] {
  return facts
    .filter(([label, value]) => !/code|password|otp/i.test(label) && !says(value, shown))
    .slice(0, most);
}

/** An amount as written, such as "₹18,240": its sign and its number. */
function amountOf(text: string): { sign: string; value: number } | null {
  const found = text.match(/^\s*([^\d-]*?)\s*(\d[\d,]*(?:\.\d+)?)/);
  if (!found) return null;
  return { sign: found[1]!, value: Number(found[2]!.replace(/,/g, '')) };
}

export function money(value: number, sign: string): string {
  const style = sign === '₹' || /rs|inr/i.test(sign) ? 'en-IN' : 'en-US';
  return `${sign}${value.toLocaleString(style, { maximumFractionDigits: 2 })}`;
}

/** What amounts add up to; null where there are none or they are in different money. */
export function total(amounts: (string | null)[]): string | null {
  const read = amounts.flatMap((a) => (a ? (amountOf(a) ?? []) : []));
  const sign = read[0]?.sign;
  if (sign === undefined || read.some((a) => a.sign !== sign)) return null;
  return money(
    read.reduce((sum, a) => sum + a.value, 0),
    sign,
  );
}

/** What was spent on each of the last seven days, today last. Money coming in is left out. */
export function week(payments: Item[], today: string) {
  const spent = payments.filter((p) => p.direction !== 'in');
  const read = spent.flatMap((p) => {
    const amount = p.amount ? amountOf(p.amount) : null;
    return amount ? { ...amount, ago: -daysUntil(p.at, today) } : [];
  });
  const sign = read[0]?.sign ?? '';
  const days = [6, 5, 4, 3, 2, 1, 0].map((ago) => {
    const value = read
      .filter((a) => a.ago === ago && a.sign === sign)
      .reduce((sum, a) => sum + a.value, 0);
    const day = new Date(Date.parse(`${today}T12:00:00Z`) - ago * 86_400_000);
    const name = ago ? day.toLocaleDateString('en-GB', { weekday: 'short' }) : 'Today';
    return { name, value, text: money(value, sign) };
  });
  return {
    days,
    sum: money(
      days.reduce((s, d) => s + d.value, 0),
      sign,
    ),
    any: read.length > 0,
  };
}

/** "Sun 27 Dec, 09:42", or Today or Yesterday in place of the day. */
export function longWhen(at: string, today: string): string {
  const time = localNow(new Date(at)).time;
  const days = daysUntil(at, today);
  if (days === 0) return `Today, ${time}`;
  if (days === -1) return `Yesterday, ${time}`;
  return `${shortDate(at.slice(0, 10))}, ${time}`;
}

/** A fact of a thing by its label. */
export const factOf = (item: Pick<Item, 'facts'>, label: RegExp) =>
  item.facts.find(([name]) => label.test(name))?.[1];

/** The day a step was reached, short: "22 Dec". What is no date stays as said. */
export function stepDay(at: string): string {
  if (!/^\d{4}-\d\d-\d\d/.test(at)) return at;
  const day = new Date(`${at.slice(0, 10)}T12:00:00Z`);
  return day.toLocaleDateString('en-GB', { day: 'numeric', month: 'short', timeZone: 'UTC' });
}
