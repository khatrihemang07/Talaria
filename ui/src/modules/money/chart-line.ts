/** Where everything in Analysis's line charts goes: scale, ticks, lines, gaps and words. */
import { balanceSaid, dayLong, monthFull, monthName, rupees, shortMonth } from './format';
import type { MoneyFlow, MoneyPoint } from './types';

/** `null` where nothing is known: the line stops there, and is never drawn to nothing. */
export type Spot = { x: number; y: number; dash: boolean } | null;
type At = { x: number; y: number };

export const dayNumber = (day: string) => Date.parse(`${day}T00:00:00Z`) / 86_400_000;

/** Round steps of 1, 2, 2.5 or 5 of a power of ten, from at or under `lo` to at or over `hi`. */
export function niceTicks(lo: number, hi: number, about = 4): number[] {
  const raw = (hi - lo || Math.abs(hi) || 10_000) / about;
  const power = 10 ** Math.floor(Math.log10(raw));
  const step = [1, 2, 2.5, 5, 10].map((m) => m * power).find((s) => s >= raw)!;
  const first = Math.floor(lo / step);
  const last = Math.max(Math.ceil(hi / step), first + 1);
  return Array.from({ length: last - first + 1 }, (_, i) => Math.round((first + i) * step));
}

/** Thousands, lakhs and crores of rupees. */
function unitOf(rupeesSize: number): [number, string] {
  if (rupeesSize >= 1e7) return [1e7, 'Cr'];
  if (rupeesSize >= 1e5) return [1e5, 'L'];
  return rupeesSize >= 1e3 ? [1e3, 'k'] : [1, ''];
}
const sized = (paise: number, places: (unit: number) => number) => {
  const size = Math.abs(paise) / 100;
  const [unit, letter] = unitOf(size);
  const fixed = (size / unit).toFixed(places(unit));
  const figure = fixed.includes('.') ? fixed.replace(/\.?0+$/, '') : fixed;
  return `${paise < 0 ? '−' : ''}₹${figure}${letter}`;
};

/** `₹43k`, `₹1.3L`: for under a month and on a mark. */
export const shortAmount = (paise: number) =>
  sized(paise, (unit) => (unit === 1e7 || unit === 1e5 ? 2 : 0));

/** A tick's words, with as many decimals as tell it from the next. */
export const tickLabel = (paise: number, step: number) =>
  sized(paise, (unit) => {
    const each = step / 100 / unit;
    return [0, 1, 2].find((d) => Math.abs(each * 10 ** d - Math.round(each * 10 ** d)) < 1e-6) ?? 3;
  });

const move = (p: At) => `${p.x.toFixed(1)} ${p.y.toFixed(1)}`;

/** The stretches of a line: cut where nothing is known, dashed where an end of one is so. */
export function runs(spots: Spot[]): { d: string; dash: boolean }[] {
  const all: { d: string; dash: boolean }[] = [];
  let open: (typeof all)[number] | null = null;
  for (let i = 1; i < spots.length; i++) {
    const a = spots[i - 1];
    const b = spots[i];
    if (!a || !b) {
      open = null;
      continue;
    }
    const dash = a.dash || b.dash;
    if (open && open.dash === dash) open.d += `L${move(b)}`;
    else {
      open = { d: `M${move(a)}L${move(b)}`, dash };
      all.push(open);
    }
  }
  return all;
}

/** Points with no line to either side, which only a mark can show. */
export const alone = (spots: Spot[]) =>
  spots.filter((s, i) => !!s && !spots[i - 1] && !spots[i + 1]) as At[];

/** The ground between two lines, cut where they cross. `over`: the second is above the first. */
export function gaps(first: Spot[], second: Spot[]): { d: string; over: boolean }[] {
  const all: { d: string; over: boolean }[] = [];
  const area = (points: At[], over: boolean) =>
    all.push({ d: `M${points.map(move).join('L')}Z`, over });
  for (let i = 1; i < first.length; i++) {
    const [a, b, c, d] = [first[i - 1], first[i], second[i - 1], second[i]];
    if (!a || !b || !c || !d) continue;
    // Down the screen is less: above nothing, the first line is the higher.
    const g0 = c.y - a.y;
    const g1 = d.y - b.y;
    if (g0 * g1 < 0) {
      const t = g0 / (g0 - g1);
      const cross = { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t };
      area([a, cross, c], g0 < 0);
      area([cross, b, d], g1 < 0);
    } else area([a, b, d, c], g0 + g1 < 0);
  }
  return all;
}

export function nearest(xs: number[], x: number): number {
  let best = 0;
  for (let i = 1; i < xs.length; i++) if (Math.abs(xs[i]! - x) < Math.abs(xs[best]! - x)) best = i;
  return best;
}

/** A small line of months, on its own scale from nothing. */
export function sparkSpots(values: number[], part: boolean[], width: number, height: number) {
  const most = Math.max(1, ...values);
  const n = values.length;
  return values.map((v, i) => ({
    x: n > 1 ? 3 + ((width - 6) * i) / (n - 1) : width / 2,
    y: height - 4 - ((height - 8) * Math.max(0, v)) / most,
    dash: !!part[i],
  }));
}

/** One place a chart can be read at. */
export type Point = {
  x: number;
  dots: At[];
  title: string;
  value: string;
  rows: { name: string; value: string; colour: string }[];
  said: string;
  /** What opening it is called, and what is opened. None where there is nothing to open. */
  button: string | null;
  opens: string | null;
};
export type Drawn = {
  width: number;
  height: number;
  left: number;
  top: number;
  base: number;
  grid: { y: number; label: string; zero: boolean }[];
  areas: { d: string; over: boolean }[];
  lines: { d: string; cls: string }[];
  marks: { x: number; y: number; cls: string; square: boolean }[];
  texts: { x: number; y: number; text: string; cls: string; anchor: 'start' | 'middle' | 'end' }[];
  points: Point[];
  /** What is said under it, which depends on what had room. */
  note: string;
};

/** `zoom` is how much larger than usual words are drawn. */
export type Size = { width: number; zoom: number; phone: boolean };

/** About how wide a letter of a chart's words is. */
const LETTER = 7.4;

function frame(size: Size, lo: number, hi: number, room: { right: number; bottom: number }) {
  const { width, zoom, phone } = size;
  const ticks = niceTicks(lo, hi, 4);
  const step = ticks[1]! - ticks[0]!;
  const labels = ticks.map((t) => tickLabel(t, step));
  const height = Math.round((phone ? 270 : 340) * Math.min(zoom, 1.25));
  const left = Math.round((Math.max(...labels.map((l) => l.length)) * LETTER + 8) * zoom);
  const top = Math.round(24 * zoom);
  const base = height - Math.round(room.bottom * zoom);
  const [low, high] = [ticks[0]!, ticks.at(-1)!];
  const y = (v: number) => base - ((v - low) / (high - low)) * (base - top);
  const drawn: Drawn = {
    width,
    height,
    left,
    top,
    base,
    grid: ticks.map((t, i) => ({ y: Math.round(y(t)) + 0.5, label: labels[i]!, zero: t === 0 })),
    areas: [],
    lines: [],
    marks: [],
    texts: [],
    points: [],
    note: '',
  };
  return { drawn, y, plot: Math.max(1, width - left - room.right) };
}

/** A month of the flow, with whether only part of it is looked at, and which part. */
export type FlowMonth = MoneyFlow & { part: string | null };

export function flowDrawn(months: FlowMonth[], size: Size): Drawn {
  const { width, zoom, phone } = size;
  const n = months.length;
  const out = months.map((m) => m.spent + m.beside);
  const have = months.map((m) => m.state !== 'none');
  const most = Math.max(10_000, ...months.map((m) => m.moneyIn), ...out);
  const right = phone ? 6 : Math.round(80 * zoom);
  const figures = months.map((m) =>
    m.state === 'none' ? '·' : `${m.left > 0 ? '+' : ''}${shortAmount(m.left)}`,
  );
  // Figures that would run into each other take turns on up to three lines, or are left out.
  const about = (width - right - 56 * zoom) / Math.max(1, n);
  const widest = Math.max(...figures.map((f) => f.length)) * LETTER * zoom;
  const rows = Math.max(1, Math.ceil((widest + 4) / about));
  const said = rows <= 3 ? rows : 0;
  // Refunds can leave less than nothing spent in a month.
  const least = Math.min(0, ...months.map((m) => m.moneyIn), ...out);
  const { drawn, y, plot } = frame(size, least, most, { right, bottom: 28 + 16 * said });
  const slot = plot / Math.max(1, n);
  const x = (i: number) => drawn.left + slot * (i + 0.5);
  const spots = (values: number[]): Spot[] =>
    months.map((m, i) =>
      have[i] ? { x: x(i), y: y(values[i]!), dash: m.state === 'partly' || !!m.part } : null,
    );
  const ins = spots(months.map((m) => m.moneyIn));
  const outs = spots(out);
  drawn.areas = gaps(ins, outs);
  drawn.note = said ? 'Under each month: left over.' : 'Read a month for what was left over.';
  for (const [list, cls] of [
    [outs, 'out'],
    [ins, 'in'],
  ] as const) {
    for (const r of runs(list)) drawn.lines.push({ d: r.d, cls: r.dash ? `${cls} dash` : cls });
    // Many months leave no room for a mark each.
    const marked = slot >= 9 ? list.filter((s) => !!s) : alone(list);
    for (const s of marked) drawn.marks.push({ x: s!.x, y: s!.y, cls, square: cls === 'out' });
  }
  // Each line is named at its end, the upper a little high and the lower a little low.
  const last = have.lastIndexOf(true);
  if (last >= 0) {
    const inUp = ins[last]!.y <= outs[last]!.y;
    const up = inUp ? ins[last]! : outs[last]!;
    const down = inUp ? outs[last]! : ins[last]!;
    const below = Math.min(down.y + (phone ? 17 * zoom : 4), drawn.base - 4);
    const above = Math.min(up.y + (phone ? -9 : 4), below - 16 * zoom);
    for (const [spot, isIn, at] of [
      [up, inUp, above],
      [down, !inUp, below],
    ] as const) {
      const name = isIn ? 'Money in' : 'Money out';
      drawn.texts.push({
        x: phone ? Math.min(spot.x + 10, width - 2) : spot.x + 11,
        y: at,
        text: phone ? (isIn ? 'In' : 'Out') : name,
        cls: isIn ? 'tag in' : 'tag out',
        anchor: phone ? 'end' : 'start',
      });
    }
  }
  const years = new Set(months.map((m) => m.month!.slice(0, 4))).size > 1 && n > 12;
  const name = (month: string) =>
    years ? `${shortMonth(month)} ${month.slice(2, 4)}` : shortMonth(month);
  const each = Math.max(1, Math.ceil(((years ? 6 : 3) * LETTER * zoom + 6) / slot));
  months.forEach((m, i) => {
    // Counted back from the newest, which is always named.
    if ((n - 1 - i) % each === 0)
      drawn.texts.push({
        x: x(i),
        y: drawn.base + 18 * zoom,
        text: name(m.month!),
        cls: 'mlabel',
        anchor: 'middle',
      });
    if (said)
      drawn.texts.push({
        x: x(i),
        y: drawn.base + (36 + 16 * (i % said)) * zoom,
        text: figures[i]!,
        cls: have[i] && m.left < 0 ? 'mfig neg' : 'mfig',
        anchor: 'middle',
      });
    const none = !have[i];
    const month = m.month!;
    const title = `${monthFull(month)}${m.part || m.state === 'partly' ? ', part of the month' : ''}`;
    const value = none
      ? 'No statements'
      : m.left < 0
        ? `${rupees(-m.left)} more out than in`
        : `${rupees(m.left)} left over`;
    const row = (label: string, amount: number, colour = 'transparent') => ({
      name: label,
      value: rupees(amount),
      colour,
    });
    drawn.points.push({
      x: x(i),
      dots: none ? [] : [ins[i]!, outs[i]!],
      title,
      value,
      rows: none
        ? []
        : [
            row('Money in', m.moneyIn, 'var(--money-in)'),
            row('Spent', m.spent),
            row('Loans', m.beside),
            row('Set aside', m.aside),
            row('Stayed in the bank', m.stayed),
          ],
      said: `${title}: ${none ? value : `in ${rupees(m.moneyIn)}, out ${rupees(out[i]!)}, ${value}`}`,
      button: none ? null : `Open ${monthName(month)} on Overview`,
      opens: none ? null : month,
    });
  });
  return drawn;
}

/** The last day of a month, of any day in it. */
const lastDay = (day: string) =>
  new Date(Date.UTC(Number(day.slice(0, 4)), Number(day.slice(5, 7)), 0))
    .toISOString()
    .slice(0, 10);

export function balanceDrawn(
  course: MoneyPoint[],
  of: { from: string; to: string; owed: boolean; today: string },
  size: Size,
): Drawn {
  const { width, zoom } = size;
  const known = course.filter((p) => p.amount !== null);
  const values = known.map((p) => p.amount!);
  const min = values.length ? Math.min(...values) : 0;
  const max = values.length ? Math.max(...values) : 0;
  const pad = (max - min || Math.abs(max) || 100_000) * 0.12;
  // What is all above nothing is not given ground below it.
  const lo = min >= 0 ? Math.max(0, min - pad) : min - pad;
  // Below nothing, the line for nothing is always there to be measured from.
  const hi = max < 0 ? Math.max(0, max + pad) : max + pad;
  const { drawn, y, plot } = frame(size, lo, hi, { right: 12, bottom: 30 });
  const begin = course[0]?.day ?? of.from;
  const newest = course.at(-1)?.day ?? begin;
  const till = of.to < of.today ? of.to : of.today;
  const end = till > newest ? till : newest;
  const total = dayNumber(end) - dayNumber(begin) || 1;
  const x = (day: string) =>
    drawn.left + 8 + (plot - 14) * ((dayNumber(day) - dayNumber(begin)) / total);
  const spots: Spot[] = course.map((p) =>
    p.amount === null ? null : { x: x(p.day), y: y(p.amount), dash: p.incomplete },
  );
  const cls = of.owed ? 'bal owed' : 'bal';
  if (drawn.grid.length && lo > 0) drawn.note = 'The scale does not start at zero.';
  for (const r of runs(spots)) drawn.lines.push({ d: r.d, cls: r.dash ? `${cls} dash` : cls });
  for (const s of alone(spots)) drawn.marks.push({ x: s.x, y: s.y, cls, square: false });

  // Highest, lowest, last and first, each said where it stands if there is room.
  const at = (p: MoneyPoint) => ({ p, x: x(p.day), y: y(p.amount!) });
  const wanted = [
    [...known].reverse().find((p) => p.amount === max),
    known.find((p) => p.amount === min),
    known.at(-1),
    known[0],
  ];
  const taken: { x: number; y: number; w: number }[] = [];
  wanted.forEach((point, i) => {
    if (!point || wanted.indexOf(point) < i) return;
    const spot = at(point);
    const text = shortAmount(point.amount!);
    const w = text.length * LETTER * zoom;
    const left = Math.max(drawn.left + 2, Math.min(spot.x - w / 2, width - w - 2));
    const above = spot.y - 10;
    const below = spot.y + 18 * zoom;
    const where = (i === 1 ? [below, above] : [above, below, above - 16 * zoom]).find(
      (h) =>
        h > 10 * zoom &&
        h < drawn.base - 3 &&
        !taken.some(
          (t) => Math.abs(t.y - h) < 15 * zoom && left < t.x + t.w + 4 && t.x < left + w + 4,
        ),
    );
    drawn.marks.push({ x: spot.x, y: spot.y, cls, square: false });
    if (where === undefined) return;
    taken.push({ x: left, y: where, w });
    drawn.texts.push({ x: left, y: where, text, cls: 'vlabel', anchor: 'start' });
  });

  // The months along the foot, at their first day or their middle, as many as fit.
  const daily = dayNumber(end) - dayNumber(of.from) < 92;
  const years = dayNumber(end) - dayNumber(begin) > 366;
  let free = 0;
  for (let first = `${of.from.slice(0, 7)}-01`; first <= end; ) {
    const last = lastDay(first);
    const from = first < of.from ? of.from : first;
    const mid = daily
      ? dayNumber(from)
      : (dayNumber(from) + dayNumber(last < end ? last : end)) / 2;
    const day = new Date(Math.floor(mid) * 86_400_000).toISOString().slice(0, 10);
    const short = shortMonth(from);
    const text = daily
      ? `${Number(from.slice(8))} ${short}`
      : years
        ? `${short} ${from.slice(2, 4)}`
        : short;
    const w = text.length * LETTER * zoom;
    const centre = Math.max(drawn.left + w / 2, Math.min(x(day), width - w / 2));
    if (from <= end && centre - w / 2 >= free) {
      free = centre + w / 2 + 6;
      drawn.texts.push({
        x: centre,
        y: drawn.base + 20 * zoom,
        text,
        cls: 'mlabel',
        anchor: 'middle',
      });
    }
    first = new Date((dayNumber(last) + 1) * 86_400_000).toISOString().slice(0, 10);
  }

  drawn.points = known.map((p) => {
    const spot = at(p);
    const said = dayLong(p.day, of.today);
    const title = `${said}${p.incomplete ? ', incomplete' : ''}`;
    const amount = { amount: p.amount!, owed: of.owed };
    const value = `${balanceSaid(amount)}${of.owed && p.amount! >= 0 ? ' owed' : ''}`;
    return {
      x: spot.x,
      dots: [{ x: spot.x, y: spot.y }],
      title,
      value,
      rows: [],
      said: `${title}: ${value}`,
      button: `Open Balances on ${said}`,
      opens: p.day,
    };
  });
  return drawn;
}
