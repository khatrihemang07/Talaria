/** The line charts' geometry and Analysis's sentences, apart from any screen. */
import { describe, expect, it } from 'vitest';
import { partSaid, periodSaid, spanSaid } from './analysis-words';
import {
  alone,
  balanceDrawn,
  type FlowMonth,
  flowDrawn,
  gaps,
  nearest,
  niceTicks,
  paceDrawn,
  runs,
  shortAmount,
  tickLabel,
} from './chart-line';

const spot = (x: number, y: number, dash = false) => ({ x, y, dash });
const size = { width: 700, zoom: 1, phone: false };

describe('the scale', () => {
  it('takes round steps that hold everything, below nothing too', () => {
    expect(niceTicks(0, 2_60_000_00)).toEqual([0, 1, 2, 3].map((n) => n * 1_00_000_00));
    expect(niceTicks(-30_000_00, 70_000_00)).toEqual(
      [-50, -25, 0, 25, 50, 75].map((n) => n * 1_000_00),
    );
    expect(niceTicks(0, 0).length).toBeGreaterThan(1);
  });

  it('writes thousands, lakhs and crores', () => {
    expect([43_000_00, 1_30_000_00, 2_50_00_000_00, -10_000_00, 800_00].map(shortAmount)).toEqual([
      '₹43k',
      '₹1.3L',
      '₹2.5Cr',
      '−₹10k',
      '₹800',
    ]);
    // Ticks close together are told apart.
    expect(tickLabel(1_02_500_00, 2_500_00)).toBe('₹1.025L');
  });
});

describe('a line', () => {
  it('stops where nothing is known, and is dashed where a point is so', () => {
    const spots = [spot(0, 0), spot(1, 1), null, spot(3, 3), spot(4, 4), spot(5, 5, true)];
    expect(runs(spots).map((r) => [r.d.split('L').length, r.dash])).toEqual([
      [2, false],
      [2, false],
      [2, true],
    ]);
    expect(alone([spot(0, 0), null, spot(2, 2), null])).toHaveLength(2);
    expect(runs([spot(0, 0)])).toEqual([]);
  });

  it('cuts the ground between two lines where they cross', () => {
    const made = gaps([spot(0, 0), spot(10, 10)], [spot(0, 10), spot(10, 0)]);
    expect(made.map((g) => g.over)).toEqual([false, true]);
    expect(made[0]!.d).toContain('5.0 5.0');
  });

  it('is read at the nearest point', () => {
    expect(nearest([0, 10, 20], 14)).toBe(1);
    expect(nearest([0, 10, 20], 16)).toBe(2);
  });
});

const month = (n: number, more: Partial<FlowMonth> = {}): FlowMonth => ({
  month: `${2017 + Math.floor(n / 12)}-${String((n % 12) + 1).padStart(2, '0')}`,
  state: 'open',
  moneyIn: 2_00_000_00,
  spent: 1_00_000_00,
  left: 1_00_000_00,
  parts: [],
  part: null,
  ...more,
});

describe('the chart of in and out', () => {
  it('breaks over a month without statements, and names a part month', () => {
    const drawn = flowDrawn(
      [month(0, { part: '5 to 31 January' }), month(1, { state: 'none' }), month(2)],
      size,
    );
    expect(drawn.lines).toEqual([]);
    expect(drawn.marks).toHaveLength(4);
    expect(drawn.points[0]!.title).toBe('January 2017, part of the month');
    expect(drawn.points[1]!.value).toBe('No statements');
    expect(drawn.points[1]!.opens).toBeNull();
  });

  it('draws no money in for a month not all in that has none yet', () => {
    const drawn = flowDrawn([month(0), month(1, { state: 'partly', moneyIn: 0 })], size);
    expect(drawn.points[1]!.value).toBe('Money in not in yet');
    expect(drawn.points[1]!.said).toBe(
      'February 2017, part of the month: spent ₹1,00,000, Money in not in yet',
    );
    expect(drawn.points[1]!.rows.map((r) => r.name)).toEqual(['Spent']);
    expect(drawn.points[1]!.dots).toHaveLength(1);
  });

  it('holds ten years without words running into each other', () => {
    const drawn = flowDrawn(
      Array.from({ length: 120 }, (_, i) => month(i)),
      size,
    );
    const names = drawn.texts.filter((t) => t.cls === 'mlabel');
    for (let i = 1; i < names.length; i++)
      expect(names[i]!.x - names[i - 1]!.x).toBeGreaterThan(30);
    expect(drawn.texts.some((t) => t.cls === 'mfig')).toBe(false);
    expect(drawn.points).toHaveLength(120);
  });
});

/** Where the letters of a value begin, as wide as the chart reckons them. */
const begins = (t: { x: number; text: string; anchor?: string }, zoom = 1) => {
  const wide = t.text.length * 7.4 * zoom;
  return t.x - (t.anchor === 'end' ? wide : t.anchor === 'middle' ? wide / 2 : 0);
};

describe('the chart of a balance', () => {
  const of = { from: '2026-06-01', to: '2026-11-30', owed: false, today: '2026-12-26' };
  const point = (day: string, amount: number | null) => ({
    day,
    amount,
    incomplete: false,
    estimated: false,
    afterCards: null,
  });

  it('has a zero line below nothing, and breaks at what is not known', () => {
    const drawn = balanceDrawn(
      [
        point('2026-05-31', 50_000_00),
        point('2026-07-31', -20_000_00),
        point('2026-08-31', null),
        point('2026-09-30', 10_000_00),
      ],
      of,
      size,
    );
    expect(drawn.grid.some((g) => g.zero)).toBe(true);
    expect(drawn.lines).toHaveLength(1);
    expect(drawn.points.map((p) => p.value)).toEqual(['₹50,000', '−₹20,000', '₹10,000']);
  });

  it('keeps the line for nothing in sight where all is below it', () => {
    const drawn = balanceDrawn(
      [point('2026-06-30', -9_00_000_00), point('2026-07-31', -8_00_000_00)],
      of,
      size,
    );
    expect(drawn.grid.some((g) => g.zero)).toBe(true);
  });

  it('lists each bank’s balance of the day beside Net balance, where it has one', () => {
    const held = (amount: number, estimated = false) => ({ amount, estimated });
    const banks = [
      { name: 'Harbour Bank', at: new Map([['2026-07-31', held(30_000_00)]]) },
      {
        name: 'Northway Bank',
        at: new Map([
          ['2026-06-30', held(1_000_00)],
          ['2026-07-31', held(20_000_00)],
        ]),
      },
    ];
    const course = [point('2026-06-30', 1_000_00), point('2026-07-31', 50_000_00)];
    const [first, last] = balanceDrawn(course, { ...of, banks }, size).points;
    expect(first!.rows.map((r) => r.name)).toEqual(['Northway Bank']);
    expect(last!.rows.map((r) => `${r.name} ${r.value}`)).toEqual([
      'Harbour Bank ₹30,000',
      'Northway Bank ₹20,000',
    ]);
    expect(last!.said).toBe('31 July: ₹50,000, Harbour Bank ₹30,000, Northway Bank ₹20,000');
    expect(balanceDrawn(course, of, size).points[1]!.rows).toEqual([]);
  });

  it('keeps two values at the end apart on a phone, or leaves one out', () => {
    // A climb all year that ends a little under its highest.
    const course = [
      point('2026-01-01', 59_000_00),
      point('2026-06-30', 1_60_000_00),
      point('2026-11-05', 2_44_000_00),
      point('2026-12-26', 2_31_000_00),
    ];
    const of2 = { from: '2026-01-01', to: '2026-12-26', owed: false, today: '2026-12-26' };
    const drawn = balanceDrawn(
      course,
      { ...of2, zero: true, tall: 240 },
      {
        width: 328,
        zoom: 1,
        phone: true,
      },
    );
    const values = drawn.texts.filter((t) => t.cls === 'vlabel');
    expect(values.map((t) => t.text)).toContain('₹2.31L');
    for (const a of values)
      for (const b of values) {
        const [left, other] = [begins(a), begins(b)];
        const across =
          left < other + b.text.length * 7.4 + 8 && other < left + a.text.length * 7.4 + 8;
        if (a !== b && across) expect(Math.abs(a.y - b.y)).toBeGreaterThanOrEqual(28);
      }
  });

  it('never puts a value nearer to the dot of another than to its own', () => {
    for (const zoom of [1, 1.5, 2])
      for (const peak of ['2026-10-01', '2026-11-01', '2026-11-20']) {
        const course = [
          point('2026-01-01', 476_000_00),
          point('2026-02-01', 253_000_00),
          point('2026-09-28', 550_000_00),
          point(peak, 740_000_00),
          point('2026-11-28', 585_000_00),
          { ...point('2026-12-26', 597_000_00), estimated: true },
        ];
        const of2 = { from: '2026-01-01', to: '2026-12-31', owed: false, today: '2026-12-26' };
        const drawn = balanceDrawn(
          course,
          { ...of2, zero: true, tall: 240 },
          { width: 328, zoom, phone: true },
        );
        // The last value's dot comes first, and the highest's is the one on top.
        const own = drawn.marks[0]!;
        const top = drawn.marks.reduce((a, b) => (b.y < a.y ? b : a));
        for (const t of drawn.texts.filter((t) => t.text.endsWith('₹5.97L'))) {
          const left = begins(t, zoom);
          const under = top.x > left && top.x < left + t.text.length * 7.4 * zoom;
          if (under) expect(Math.abs(t.y - top.y)).toBeGreaterThan(Math.abs(t.y - own.y));
        }
      }
  });

  it('sets a value by its dot however wide its letters turn out', () => {
    const of2 = { from: '2026-01-01', to: '2026-12-31', owed: false, today: '2026-12-26' };
    const course = [
      point('2026-01-01', 476_000_00),
      point('2026-06-30', 740_000_00),
      { ...point('2026-12-26', 597_000_00), estimated: true },
    ];
    for (const zoom of [1, 1.5, 2]) {
      const drawn = balanceDrawn(course, { ...of2, zero: true }, { width: 328, zoom, phone: true });
      const last = drawn.texts.find((t) => t.text.endsWith('₹5.97L'))!;
      expect([last.anchor, last.x]).toEqual(['end', 326]);
      const peak = drawn.texts.find((t) => t.text === '₹7.4L')!;
      expect([peak.anchor, peak.x]).toEqual(['middle', drawn.marks[1]!.x]);
      expect(drawn.texts.find((t) => t.text === '₹4.76L')!.anchor).toBe('start');
    }
  });

  it('always says the last value, also right beside a peak of nearly the same', () => {
    const of2 = { from: '2025-12-31', to: '2026-12-26', owed: false, today: '2026-12-26' };
    for (const width of [328, 560])
      for (const zoom of [1, 1.5, 2]) {
        const drawn = balanceDrawn(
          [
            point('2025-12-31', 3_28_000_00),
            point('2026-06-30', 5_90_000_00),
            point('2026-11-30', 8_33_000_00),
            { ...point('2026-12-26', 8_29_000_00), estimated: true },
          ],
          of2,
          { width, zoom, phone: width < 400 },
        );
        const said = drawn.texts.filter((t) => t.cls === 'vlabel').map((t) => t.text);
        expect(said.some((t) => t.endsWith('₹8.29L'))).toBe(true);
      }
  });

  it('shows one point as a mark, and none as nothing', () => {
    expect(balanceDrawn([point('2026-06-30', 100)], of, size).marks.length).toBeGreaterThan(0);
    const none = balanceDrawn([], of, size);
    expect(none.points).toEqual([]);
    expect(none.lines).toEqual([]);
  });
});

describe('the chart of a month against a usual one', () => {
  const pace = {
    month: '2026-12',
    to: '2026-12-03',
    spent: [100_00, 400_00, 900_00],
    usual: Array.from({ length: 31 }, (_, i) => (i + 1) * 200_00),
    change: 300_00,
    sentence: '₹300 more than usual by the 3rd.',
  };

  it('runs as far as is known against a usual month that runs to the end', () => {
    const drawn = paceDrawn(pace, '2026-12-03', size);
    expect(drawn.lines.map((l) => l.cls)).toEqual(['usual dash', 'spent']);
    expect(drawn.points).toHaveLength(31);
    expect(drawn.points[2]!.said).toBe('3 December: ₹900 spent, A usual month ₹600');
    expect(drawn.points[2]!.opens).toBe('2026-12-03');
    expect(drawn.points[3]!.value).toBe('₹800 in a usual month');
    expect(drawn.points[3]!.opens).toBeNull();
    expect(drawn.texts.map((t) => t.text)).toContain('Usual month');
    expect(drawn.texts.map((t) => t.text)).toContain('31 Dec');
  });

  it('runs on in dashes past the day everything is known up to', () => {
    const spent = [...pace.spent, 1_000_00];
    const lines = (to: string | null) =>
      paceDrawn({ ...pace, to, spent, usual: [] }, '2026-12-04', size).lines.map((l) => l.cls);
    expect(lines('2026-12-02')).toEqual(['spent', 'spent dash']);
    expect(lines(null)).toEqual(['spent dash']);
    expect(paceDrawn({ ...pace, spent }, '2026-12-04', size).points[3]!.opens).toBe('2026-12-04');
  });

  it('sets the last day’s words from their end, so that the edge cuts none', () => {
    const drawn = paceDrawn(pace, '2026-12-03', { width: 300, zoom: 1, phone: true });
    const last = drawn.texts.find((t) => t.text === '31 Dec')!;
    expect([last.anchor, last.x]).toEqual(['end', 299]);
  });

  it('stops where what is known does, with no usual month to go by', () => {
    const drawn = paceDrawn({ ...pace, usual: [], change: null }, '2026-12-03', size);
    expect(drawn.points).toHaveLength(3);
    expect(drawn.texts.map((t) => t.text)).not.toContain('Usual month');
  });
});

describe('a period', () => {
  it('is named by its months or its days', () => {
    expect(spanSaid({ from: '2025-12-01', to: '2026-05-31' })).toBe('December 2025 to May 2026');
    expect(spanSaid({ from: '2026-06-05', to: '2026-11-12' })).toBe('5 Jun to 12 Nov 2026');
  });

  const today = '2026-12-26';
  it.each([
    ['this_month', '2026-12-01', today, 'December 2026, so far'],
    ['six', '2026-06-01', today, 'June to 26 December 2026'],
    ['twelve', '2025-12-01', today, 'December 2025 to 26 December 2026'],
    ['last_month', '2026-11-01', '2026-11-30', 'November 2026'],
    ['custom', '2026-05-01', '2027-12-31', '1 May 2026 to 31 December 2027'],
  ] as const)('of %s from %s is said between the arrows', (kind, from, to, said) =>
    expect(periodSaid(kind, { from, to }, today)).toBe(said),
  );

  it('names the part of a month at its ends', () => {
    const span = { from: '2026-06-05', to: '2026-08-12' };
    expect(partSaid('2026-06', span)).toBe('5 to 30 June');
    expect(partSaid('2026-07', span)).toBeNull();
    expect(partSaid('2026-08', span)).toBe('1 to 12 August');
  });
});
