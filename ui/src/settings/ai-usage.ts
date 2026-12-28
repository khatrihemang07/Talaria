/** How what AI used is said. What a service did not report is said so, never shown as nothing. */
import type { AiTotals, AiUsageDay } from '../lib/client/bindings';
import { shortDate } from '../shell/dates';
import { dollars as money } from '../shell/words';

const COUNT = new Intl.NumberFormat('en-US', { notation: 'compact', maximumFractionDigits: 1 });

export { money };

/** What one module used in one column of the chart. */
export type Part = {
  module: string | null;
  name: string;
  requests: number;
  /** Null when no cost is known; the same for tokens. */
  usd: number | null;
  tokens: number | null;
  noCost: number;
};
export type Column = { key: string; parts: Part[] };

/** All time goes by month once it spans more days than this. */
const DAILY = 31;
const DAY_MS = 86_400_000;
const stamp = (date: string) => Date.parse(`${date}T00:00:00Z`);
const added = (a: number | null, b: number | null) =>
  a === null && b === null ? null : (a ?? 0) + (b ?? 0);

/** A column a day, or a month, up to today, those with nothing among them. */
export function chartColumns(
  days: AiUsageDay[],
  period: 'month' | 'all',
  today: string,
): { monthly: boolean; columns: Column[] } {
  const dates = days.map((d) => d.date).sort();
  if (!dates.length) return { monthly: false, columns: [] };
  const first = period === 'month' ? `${today.slice(0, 7)}-01` : dates[0]!;
  const last = dates.at(-1)! > today ? dates.at(-1)! : today;
  const span = Math.round((stamp(last) - stamp(first)) / DAY_MS) + 1;
  const monthly = period === 'all' && span > DAILY;
  const length = monthly ? 7 : 10;
  const columns = new Map<string, Column>();
  for (let at = stamp(first); at <= stamp(last); at += DAY_MS) {
    const key = new Date(at).toISOString().slice(0, length);
    if (!columns.has(key)) columns.set(key, { key, parts: [] });
  }
  for (const { date, module, name, total } of days) {
    const parts = columns.get(date.slice(0, length))?.parts;
    if (!parts) continue;
    let part = parts.find((p) => p.module === module);
    if (!part) {
      part = { module, name, requests: 0, usd: null, tokens: null, noCost: 0 };
      parts.push(part);
    }
    part.requests += total.requests;
    part.usd = added(part.usd, total.usd);
    part.tokens = added(part.tokens, added(total.tokensIn, total.tokensOut));
    part.noCost += total.noCost;
  }
  return { monthly, columns: [...columns.values()] };
}

/** A count under ten thousand in full. */
export const count = (n: number) => (n < 10_000 ? n.toLocaleString('en-US') : COUNT.format(n));

/**
 * How wide each column is once they do not all fit: the room shared among the whole ones, so that
 * none is cut at either end. Null while they fit.
 */
export function columnWidth({
  room,
  least,
  count,
}: {
  room: number;
  least: number;
  count: number;
}) {
  if (!room || count * least <= room) return null;
  return room / Math.max(1, Math.floor(room / least));
}

export function tokens(into: number | null, out: number | null): string {
  if (into === null && out === null) return 'tokens not reported';
  const read = into === null ? 'tokens in not reported' : `${count(into)} tokens in`;
  return `${read}, ${out === null ? 'out not reported' : `${count(out)} out`}`;
}

/** One line of the breakdown. */
export type Group = { key: string; name: string; total: AiTotals; seconds?: number | null };

const size = ({ tokensIn, tokensOut }: AiTotals) => (tokensIn ?? 0) + (tokensOut ?? 0);

/** Dearest first; those of unknown cost after, the most tokens first. */
export const ranked = (groups: Group[]) =>
  [...groups].sort(
    (a, b) => (b.total.usd ?? -1) - (a.total.usd ?? -1) || size(b.total) - size(a.total),
  );

export function duration(seconds: number): string {
  if (seconds < 1) return 'under 1 s';
  const whole = Math.round(seconds);
  return whole < 60 ? `${whole} s` : `${Math.floor(whole / 60)} min ${whole % 60} s`;
}

/** `2026-12-26T10:20` by the engine's clock. */
export function when(at: string, today: string): string {
  const date = at.slice(0, 10);
  return `${date === today ? 'Today' : shortDate(date)} ${at.slice(11, 16)}`;
}

const OUTCOMES: Record<string, string> = {
  running: 'Running',
  done: 'Answered',
  stopped: 'Stopped',
  interrupted: 'Interrupted',
  not_installed: 'Not installed',
  unsupported_access: 'This tool cannot be used for it',
  signed_out: 'Signed out',
  token_refused: 'Token refused',
  token_file: 'Token file problem',
  usage_limit: 'Usage limit reached',
  key_refused: 'Key refused',
  key_missing: 'Key missing',
  unreachable: 'Could not be reached',
  unknown_model: 'Unknown model',
  own_model: 'Model could not be used',
  out_of_date: 'Tool out of date',
  too_long: 'Too long for the model',
  timed_out: 'Took too long',
  unreadable: 'Answer could not be read',
};

export const outcomeSaid = (outcome: string) => OUTCOMES[outcome] ?? 'Failed';

const FATES: Record<string, string> = {
  used: 'Sent as written',
  edited: 'Sent after changes',
  dropped: 'Not used',
};

/** What became of an answer, where the module said. */
export const fateSaid = (fate: string | null) => (fate && FATES[fate]) || '';
