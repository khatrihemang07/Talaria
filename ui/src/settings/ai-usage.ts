/** How what AI used is said. What a service did not report is said so, never shown as nothing. */
import type { AiTotals } from '../lib/client/bindings';
import { shortDate } from '../shell/dates';

const COUNT = new Intl.NumberFormat('en-US', { notation: 'compact', maximumFractionDigits: 1 });
const DOLLARS = new Intl.NumberFormat('en-US', { style: 'currency', currency: 'USD' });

export const money = (usd: number) => (usd > 0 && usd < 0.01 ? 'under $0.01' : DOLLARS.format(usd));

/** A count under ten thousand in full. */
const count = (n: number) => (n < 10_000 ? n.toLocaleString('en-US') : COUNT.format(n));

export function tokens(into: number | null, out: number | null): string {
  if (into === null && out === null) return 'tokens not reported';
  const read = into === null ? 'tokens in not reported' : `${count(into)} tokens in`;
  return `${read}, ${out === null ? 'out not reported' : `${count(out)} out`}`;
}

export const requestCounts = ({ requests, failed }: AiTotals) =>
  `${requests} ${requests === 1 ? 'request' : 'requests'}${failed ? `, ${failed} failed` : ''}`;

export function spent({ usd, noCost }: AiTotals): string {
  if (usd === null) return 'no cost reported';
  return noCost ? `${money(usd)}, with no cost reported for ${noCost}` : money(usd);
}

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
