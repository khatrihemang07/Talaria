/** Where everything in Analysis's line charts goes: scale, ticks, lines, gaps and words. */
import {
  approx,
  dayLong,
  monthFull,
  monthName,
  owedSaid,
  rupees,
  shortMonth,
  spoken,
} from './format';
import type { MoneyFlow, MoneyPace, MoneyPoint } from './types';
import { monthEnd } from './view';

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
  rows: { name: string; value: string; colour?: string }[];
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
  areas: { d: string; over: boolean; cls?: string }[];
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

export const plotHeight = ({ zoom, phone }: Omit<Size, 'width'>) =>
  Math.round((phone ? 270 : 340) * Math.min(Math.max(1, zoom), 1.25));

function frame(
  size: Size,
  lo: number,
  hi: number,
  room: { right: number; bottom: number; tall?: number },
) {
  const { width, zoom } = size;
  const ticks = niceTicks(lo, hi, 4);
  const step = ticks[1]! - ticks[0]!;
  const labels = ticks.map((t) => tickLabel(t, step));
  const height = room.tall
    ? Math.round(room.tall * Math.min(Math.max(1, zoom), 1.25))
    : plotHeight(size);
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
  const out = months.map((m) => m.spent);
  const have = months.map((m) => m.state !== 'none');
  // Nothing in, in a month not all in, is not yet known to be nothing.
  const waiting = months.map((m) => m.state === 'partly' && !m.moneyIn);
  const most = Math.max(10_000, ...months.map((m) => m.moneyIn), ...out);
  const right = phone ? 6 : Math.round(80 * zoom);
  const figures = months.map((m, i) =>
    m.state === 'none' || waiting[i] ? '·' : `${m.left > 0 ? '+' : ''}${shortAmount(m.left)}`,
  );
  // Refunds can leave less than nothing spent in a month.
  const least = Math.min(0, ...months.map((m) => m.moneyIn), ...out);
  // In one row under their months, or not at all: on two they cannot be told whose they are.
  const widest = Math.max(...figures.map((f) => f.length)) * LETTER * zoom;
  const room = frame(size, least, most, { right, bottom: 28 }).plot / Math.max(1, n);
  const said = widest + 4 <= room;
  const { drawn, y, plot } = frame(size, least, most, { right, bottom: said ? 44 : 28 });
  const slot = plot / Math.max(1, n);
  const x = (i: number) => drawn.left + slot * (i + 0.5);
  const spots = (values: number[]): Spot[] =>
    months.map((m, i) =>
      have[i] ? { x: x(i), y: y(values[i]!), dash: m.state === 'partly' || !!m.part } : null,
    );
  const ins = spots(months.map((m) => m.moneyIn)).map((s, i) => (waiting[i] ? null : s));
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
  const last = waiting.lastIndexOf(false, have.lastIndexOf(true));
  if (last >= 0 && ins[last] && outs[last]) {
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
  const spread = new Set(months.map((m) => m.month!.slice(0, 4))).size;
  const years = spread > 1;
  // Over more than two years every name says its own, at the same months each year.
  const many = n > 24;
  const apart = ((many ? 8 : 3) * LETTER * zoom + 6) / slot;
  const each = many
    ? ([1, 2, 3, 4, 6, 12, 24, 60].find((s) => s >= apart) ?? 120)
    : Math.max(1, Math.ceil(apart));
  let free = 0;
  let year = '';
  months.forEach((m, i) => {
    const month = m.month!;
    // Counted back from the newest, which keeps to the steps; over years, by the calendar.
    const count = many ? Number(month.slice(0, 4)) * 12 + Number(month.slice(5)) - 1 : n - 1 - i;
    if (count % each !== 0) return;
    const text =
      many || (years && month.slice(0, 4) !== year)
        ? `${shortMonth(month)} ${month.slice(0, 4)}`
        : shortMonth(month);
    const w = text.length * LETTER * zoom;
    const centre = Math.max(w / 2, Math.min(x(i), width - w / 2));
    if (centre - w / 2 < free) return;
    free = centre + w / 2 + 2;
    year = month.slice(0, 4);
    drawn.texts.push({
      x: centre,
      y: drawn.base + 18 * zoom,
      text,
      cls: 'mlabel',
      anchor: 'middle',
    });
  });
  months.forEach((m, i) => {
    if (said)
      drawn.texts.push({
        x: x(i),
        y: drawn.base + 36 * zoom,
        text: figures[i]!,
        cls: have[i] && m.left < 0 ? 'mfig neg' : 'mfig',
        anchor: 'middle',
      });
    const none = !have[i];
    const month = m.month!;
    const title = `${monthFull(month)}${m.part || m.state === 'partly' ? ', part of the month' : ''}`;
    const value = none
      ? 'No statements'
      : waiting[i]
        ? 'Money in not in yet'
        : m.left < 0
          ? `${rupees(-m.left)} more out than in`
          : `${rupees(m.left)} left over`;
    drawn.points.push({
      x: x(i),
      dots: none ? [] : [ins[i], outs[i]].filter((s) => !!s),
      title,
      value,
      rows: none
        ? []
        : [
            ...(waiting[i]
              ? []
              : [{ name: 'Money in', value: rupees(m.moneyIn), colour: 'var(--money-in)' }]),
            { name: 'Spent', value: rupees(m.spent) },
          ],
      // All that the tooltip shows.
      said: `${title}: ${none ? value : `${waiting[i] ? '' : `in ${rupees(m.moneyIn)}, `}spent ${rupees(m.spent)}, ${value}`}`,
      button: none ? null : `Open ${monthName(month)}`,
      opens: none ? null : month,
    });
  });
  return drawn;
}

/** Whether a line through these spots runs through this box. */
function crosses(spots: Spot[], left: number, right: number, top: number, bottom: number) {
  return spots.some((b, i) => {
    const a = spots[i - 1];
    if (!a || !b || b.x < left || a.x > right) return false;
    const y = (x: number) => a.y + ((b.y - a.y) * (x - a.x)) / (b.x - a.x || 1);
    const ends = [y(Math.max(a.x, left)), y(Math.min(b.x, right))];
    return Math.max(...ends) > top && Math.min(...ends) < bottom;
  });
}

export function balanceDrawn(
  course: MoneyPoint[],
  of: {
    from: string;
    to: string;
    owed: boolean;
    today: string;
    /** What a reading lists under its amount: each bank's of that day, where it has one. */
    banks?: { name: string; at: Map<string, { amount: number; estimated: boolean }> }[];
    /** Stands on nothing, with its ground filled: where the height of the line is what is read. */
    zero?: boolean;
    /** Lower than a chart that is a page's own subject. */
    tall?: number;
  },
  size: Size,
): Drawn {
  const { width, zoom } = size;
  const known = course.filter((p) => p.amount !== null);
  const values = known.map((p) => p.amount!);
  const min = values.length ? Math.min(...values) : 0;
  const max = values.length ? Math.max(...values) : 0;
  const pad = (max - min || Math.abs(max) || 100_000) * 0.12;
  // What is all above nothing is not given ground below it.
  const lo = min >= 0 ? (of.zero ? 0 : Math.max(0, min - pad)) : min - pad;
  // Below nothing, the line for nothing is always there to be measured from.
  const hi = max < 0 ? Math.max(0, max + pad) : max + pad;
  const { drawn, y, plot } = frame(size, lo, hi, { right: 12, bottom: 30, tall: of.tall });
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
  // Round ticks may well reach down to nothing though no amount is near it.
  if (!drawn.grid.some((g) => g.zero)) drawn.note = 'The scale does not start at zero.';
  for (const r of runs(spots)) drawn.lines.push({ d: r.d, cls: r.dash ? `${cls} dash` : cls });
  for (const s of alone(spots)) drawn.marks.push({ x: s.x, y: s.y, cls, square: false });
  if (of.zero) {
    const foot = y(Math.max(0, lo)).toFixed(1);
    // Under each stretch that is known, and nothing where it is not.
    const known = spots.map((s) => (s ? { ...s, dash: false } : null));
    for (const r of runs(known)) {
      const from = r.d.slice(1, r.d.indexOf(' '));
      const to = r.d.slice(r.d.lastIndexOf('L') + 1).split(' ')[0];
      drawn.areas.push({ d: `${r.d}L${to} ${foot}L${from} ${foot}Z`, over: false, cls: 'under' });
    }
  }

  // Last, highest, lowest and first, each said where it stands if there is room, and a value
  // that is two of them said once.
  const at = (p: MoneyPoint) => ({ p, x: x(p.day), y: y(p.amount!) });
  const wanted = [
    known.at(-1),
    [...known].reverse().find((p) => p.amount === max),
    known.find((p) => p.amount === min),
    known[0],
  ];
  const dots = wanted.flatMap((p) => (p ? [at(p)] : []));
  const taken: { x: number; y: number; w: number }[] = [];
  const written = new Set<string>();
  for (const point of wanted) {
    if (!point) continue;
    const short = shortAmount(point.amount!);
    if (written.has(short)) continue;
    written.add(short);
    const text = approx(short, point.estimated);
    const spot = at(point);
    const w = text.length * LETTER * zoom;
    const left = Math.max(drawn.left + 2, Math.min(spot.x - w / 2, width - w - 2));
    const above = spot.y - 10;
    const below = spot.y + 18 * zoom;
    const lowest = point.amount === min && min !== max;
    const places = (lowest ? [below, above] : [above, below, above - 16 * zoom]).filter(
      (h) =>
        h > 10 * zoom &&
        h < drawn.base - 3 &&
        // Two values one over the other need a line of room between them to be told apart.
        !taken.some(
          (t) => Math.abs(t.y - h) < 28 * zoom && left < t.x + t.w + 8 && t.x < left + w + 8,
        ) &&
        // Nearer to the dot of another value it would be read as that one's, which matters only
        // where the two are clearly apart.
        !dots.some(
          (d) =>
            Math.abs(d.y - spot.y) > 14 * zoom &&
            d.x > left - 6 &&
            d.x < left + w + 6 &&
            Math.abs(d.y - h + 4 * zoom) < Math.abs(spot.y - h + 4 * zoom) + 4,
        ),
    );
    // Where the line does not run through it, if there is such a place.
    const where =
      places.find((h) => !crosses(spots, left, left + w, h - 11 * zoom, h + 2)) ?? places[0];
    drawn.marks.push({ x: spot.x, y: spot.y, cls, square: false });
    if (where === undefined) continue;
    taken.push({ x: left, y: where, w });
    // By its dot, or by the edge it would run over: its width is only reckoned.
    const [set, anchor] =
      spot.x + w / 2 > width - 2
        ? ([width - 2, 'end'] as const)
        : spot.x - w / 2 < drawn.left + 2
          ? ([drawn.left + 2, 'start'] as const)
          : ([spot.x, 'middle'] as const);
    drawn.texts.push({ x: set, y: where, text, cls: 'vlabel', anchor });
  }

  // The months along the foot, only those drawn and each where its days are.
  const start = begin > of.from ? begin : of.from;
  const daily = dayNumber(end) - dayNumber(of.from) < 92;
  const years = start.slice(0, 4) !== end.slice(0, 4);
  const many = dayNumber(end) - dayNumber(start) > 731;
  // Months apart where there is no room for each, at the same ones every year.
  const widthOf = (letters: number) => letters * LETTER * zoom + 6;
  const monthWide = ((plot - 14) * 30.4) / total;
  const every =
    [1, 2, 3, 4, 6, 12, 24, 60].find((s) => s * monthWide >= widthOf(many ? 8 : 3)) ?? 120;
  let free = 0;
  let year = '';
  for (let first = `${start.slice(0, 7)}-01`; first <= end; ) {
    const last = monthEnd(first.slice(0, 7));
    const from = first < start ? start : first;
    const next = new Date((dayNumber(last) + 1) * 86_400_000).toISOString().slice(0, 10);
    const count = Number(first.slice(0, 4)) * 12 + Number(first.slice(5, 7)) - 1;
    first = next;
    if (count % every !== 0) continue;
    const mid =
      daily || every > 1
        ? dayNumber(from)
        : (dayNumber(from) + dayNumber(last < end ? last : end)) / 2;
    const day = new Date(Math.floor(mid) * 86_400_000).toISOString().slice(0, 10);
    const short = daily ? `${Number(from.slice(8))} ${shortMonth(from)}` : shortMonth(from);
    const text =
      many || (years && from.slice(0, 4) !== year) ? `${short} ${from.slice(0, 4)}` : short;
    const w = text.length * LETTER * zoom;
    const centre = Math.max(w / 2, Math.min(x(day), width - w / 2));
    if (centre - w / 2 < free) continue;
    free = centre + w / 2 + 2;
    year = from.slice(0, 4);
    drawn.texts.push({
      x: centre,
      y: drawn.base + 20 * zoom,
      text,
      cls: 'mlabel',
      anchor: 'middle',
    });
  }

  drawn.points = known.map((p) => {
    const spot = at(p);
    const said = dayLong(p.day, of.today);
    const title = `${said}${p.incomplete ? ', incomplete' : ''}`;
    const amount = { amount: p.amount!, owed: of.owed, workedOut: p.estimated };
    const value = owedSaid(amount);
    const rows = (of.banks ?? []).flatMap(({ name, at }) => {
      const held = at.get(p.day);
      return held ? [{ name, value: approx(rupees(held.amount), held.estimated) }] : [];
    });
    return {
      x: spot.x,
      dots: [{ x: spot.x, y: spot.y }],
      title,
      value,
      rows,
      said: spoken([`${title}: ${value}`, ...rows.map((r) => `${r.name} ${r.value}`)].join(', ')),
      button: `Open Accounts on ${said}`,
      opens: p.day,
    };
  });
  return drawn;
}

/** What was spent by each day of a month, against a usual one. */
export function paceDrawn(pace: MoneyPace, today: string, size: Size): Drawn {
  const { width, zoom, phone } = size;
  const { month, spent, usual } = pace;
  const days = Number(monthEnd(month).slice(8));
  const values = [0, ...spent, ...usual];
  // Room after the month for the usual line's name; on a phone it is in the keys alone.
  const right = phone || !usual.length ? 12 : Math.round(96 * zoom);
  const { drawn, y, plot } = frame(size, Math.min(...values), Math.max(10_000, ...values), {
    right,
    bottom: 30,
  });
  const x = (day: number) => drawn.left + 8 + (plot - 14) * ((day - 1) / (days - 1));
  // Past `to` not every statement is in, and the line says so by its dashes.
  const known = pace.to?.startsWith(month) ? Number(pace.to.slice(8)) : 0;
  const line = (amounts: number[], last = days): Spot[] =>
    amounts.map((amount, i) => ({ x: x(i + 1), y: y(amount), dash: i >= last }));
  const so = line(spent, known);
  const norm = line(usual);
  for (const r of runs(norm)) drawn.lines.push({ d: r.d, cls: 'usual dash' });
  for (const r of runs(so)) drawn.lines.push({ d: r.d, cls: r.dash ? 'spent dash' : 'spent' });
  if (spent.length > 1) {
    const top = so.map((s) => `${s!.x.toFixed(1)} ${s!.y.toFixed(1)}`).join('L');
    const foot = y(0).toFixed(1);
    const d = `M${top}L${x(spent.length).toFixed(1)} ${foot}L${x(1).toFixed(1)} ${foot}Z`;
    drawn.areas.push({ d, over: false, cls: 'under' });
  }
  const end = so.at(-1);
  if (end) {
    drawn.marks.push({ x: end.x, y: end.y, cls: 'spent', square: false });
    const text = rupees(spent.at(-1)!);
    const half = (text.length * LETTER * zoom) / 2;
    // Near the right edge it is set from its end, as words may be drawn wider than reckoned.
    const tight = end.x + half > width - 2;
    drawn.texts.push({
      x: tight ? width - 2 : Math.max(drawn.left + half, end.x),
      y: Math.min(end.y + 22 * zoom, drawn.base - 6),
      text,
      cls: 'vlabel',
      anchor: tight ? 'end' : 'middle',
    });
  }
  const last = norm.at(-1);
  if (last && !phone)
    drawn.texts.push({
      x: last.x + 10,
      y: last.y + 4,
      text: 'Usual month',
      cls: 'tag out',
      anchor: 'start',
    });
  // The first, the last, the day the line ends and each week's, where there is room for each.
  const wanted = [1, days, spent.length, 7, 14, 21].filter((d) => d >= 1);
  const taken: number[] = [];
  for (const day of wanted) {
    const ends = day === 1 || day === days;
    const text = ends ? `${day} ${shortMonth(month)}` : String(day);
    const centre = x(day);
    if (taken.some((t) => Math.abs(t - centre) < 6 * LETTER * zoom)) continue;
    taken.push(centre);
    const last = day === days;
    drawn.texts.push({
      x: last ? width - 1 : centre,
      y: drawn.base + 20 * zoom,
      text,
      cls: 'mlabel',
      anchor: last ? 'end' : 'middle',
    });
  }
  const length = usual.length ? days : spent.length;
  drawn.points = Array.from({ length }, (_, i) => {
    const day = `${month}-${String(i + 1).padStart(2, '0')}`;
    const title = dayLong(day, today);
    const known = i < spent.length;
    const value = known ? `${rupees(spent[i]!)} spent` : `${rupees(usual[i]!)} in a usual month`;
    const rows = known && usual.length ? [{ name: 'A usual month', value: rupees(usual[i]!) }] : [];
    return {
      x: x(i + 1),
      dots: [so[i], norm[i]].filter((s) => !!s),
      title,
      value,
      rows,
      said: [`${title}: ${value}`, ...rows.map((r) => `${r.name} ${r.value}`)].join(', '),
      button: known ? `See payments on ${title}` : null,
      opens: known ? day : null,
    };
  });
  return drawn;
}
