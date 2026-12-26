/** Matching and ordering for the command menu. */
export type Searchable = {
  sec: string;
  label: string;
  hint?: string;
  /** Listed only once something is typed. */
  later?: boolean;
  /** Module content: the first few show even before typing. */
  content?: boolean;
};

export type Match<T> = T & { hit: number[] };

/** Subsequence match that prefers word starts and unbroken runs. */
export function fuzzy(query: string, text: string): { score: number; hit: number[] } | null {
  const t = text.toLowerCase();
  const trimmed = query.toLowerCase().trim();
  const exact = t.indexOf(trimmed);
  if (exact >= 0) {
    const hit = Array.from({ length: trimmed.length }, (_, i) => exact + i);
    return { score: 100 - exact + (exact === 0 || t[exact - 1] === ' ' ? 40 : 0), hit };
  }
  const letters = query.toLowerCase().replace(/\s+/g, '');
  const hit: number[] = [];
  let at = 0;
  let score = 0;
  let prev = -2;
  for (const ch of letters) {
    let found = -1;
    if (t[prev + 1] === ch) found = prev + 1;
    else {
      for (let j = at; j < t.length; j++) {
        if (t[j] === ch && (j === 0 || t[j - 1] === ' ')) {
          found = j;
          break;
        }
      }
      if (found < 0) found = t.indexOf(ch, at);
    }
    if (found < 0) return null;
    if (found === prev + 1) score += 8;
    else if (found === 0 || t[found - 1] === ' ') score += 6;
    else score -= Math.min(4, found - at);
    hit.push(found);
    prev = found;
    at = found + 1;
  }
  return { score, hit };
}

export function filterCommands<T extends Searchable>(
  all: T[],
  query: string,
  inStep = false,
): Match<T>[] {
  const q = query.trim();
  if (!q) {
    const shown: Record<string, number> = {};
    return all
      .filter((x) => {
        if (inStep || !x.later) return true;
        if (!x.content) return false;
        shown[x.sec] = (shown[x.sec] ?? 0) + 1;
        return shown[x.sec]! <= 3;
      })
      .map((x) => ({ ...x, hit: [] }));
  }
  const found: (Match<T> & { score: number })[] = [];
  for (const x of all) {
    let m = fuzzy(q, x.label);
    if (!m && q.length > 2 && (x.hint ?? '').toLowerCase().includes(q.toLowerCase())) {
      m = { score: 1, hit: [] };
    }
    if (m && m.score > -q.length) found.push({ ...x, hit: m.hit, score: m.score });
  }
  const best = new Map<string, number>();
  for (const x of found) best.set(x.sec, Math.max(best.get(x.sec) ?? -999, x.score));
  return [...best.keys()]
    .sort((a, b) => best.get(b)! - best.get(a)!)
    .flatMap((sec) =>
      found
        .filter((x) => x.sec === sec)
        .sort((a, b) => b.score - a.score)
        .slice(0, 6),
    );
}
