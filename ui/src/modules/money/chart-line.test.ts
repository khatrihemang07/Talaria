/** The line charts' geometry and Analysis's sentences, apart from any screen. */
import { describe, expect, it } from 'vitest';
import { partSaid, periodSaid, spanSaid, splitSaid } from './analysis-words';
import {
  alone,
  balanceDrawn,
  type FlowMonth,
  flowDrawn,
  gaps,
  nearest,
  niceTicks,
  runs,
  shortAmount,
  tickLabel,
} from './chart-line';
import type { MoneyFlow } from './types';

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
  beside: 0,
  left: 1_00_000_00,
  aside: 0,
  stayed: 1_00_000_00,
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

describe('the chart of a balance', () => {
  const of = { from: '2026-06-01', to: '2026-11-30', owed: false, today: '2026-12-26' };
  const point = (day: string, amount: number | null) => ({ day, amount, incomplete: false });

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
    const banks = [
      { name: 'Harbour Bank', at: new Map([['2026-07-31', 30_000_00]]) },
      {
        name: 'Northway Bank',
        at: new Map([
          ['2026-06-30', 1_000_00],
          ['2026-07-31', 20_000_00],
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

  it('shows one point as a mark, and none as nothing', () => {
    expect(balanceDrawn([point('2026-06-30', 100)], of, size).marks.length).toBeGreaterThan(0);
    const none = balanceDrawn([], of, size);
    expect(none.points).toEqual([]);
    expect(none.lines).toEqual([]);
  });
});

const flow = (moneyIn: number, spent: number, aside: number): MoneyFlow => ({
  month: null,
  state: 'open',
  moneyIn,
  spent,
  beside: 0,
  left: moneyIn - spent,
  aside,
  stayed: moneyIn - spent - aside,
});

describe('what was left over', () => {
  it.each([
    [
      flow(1000_00, 400_00, 100_00),
      'Of ₹600 left over, ₹100 was set aside and ₹500 stayed in the bank.',
    ],
    [flow(1000_00, 400_00, 0), 'All of the ₹600 left over stayed in the bank.'],
    [flow(1000_00, 400_00, 600_00), 'All of the ₹600 left over was set aside.'],
    [
      flow(1000_00, 400_00, 900_00),
      '₹900 was set aside, ₹300 more than was left over, so the bank went down by that.',
    ],
    [flow(400_00, 1000_00, 0), '₹600 more went out than came in.'],
    [
      flow(400_00, 1000_00, 100_00),
      '₹600 more went out than came in. ₹100 was still set aside, so the bank went down by ₹700.',
    ],
    [
      flow(1000_00, 400_00, -100_00),
      '₹600 was left over and ₹100 came back out of what was set aside, so the bank went up by ₹700.',
    ],
    [flow(0, 0, 0), 'No money moved in this period.'],
  ])('is said of %o', (t, said) => expect(splitSaid(t)).toBe(said));
});

describe('a period', () => {
  it('is named by its months, its days or its financial year', () => {
    expect(spanSaid({ from: '2025-12-01', to: '2026-05-31' })).toBe('December 2025 to May 2026');
    expect(spanSaid({ from: '2026-06-05', to: '2026-11-12' })).toBe('5 Jun to 12 Nov 2026');
    expect(periodSaid('year', { from: '2026-04-01', to: '2026-11-30' })).toBe(
      '2026–27, April to November',
    );
  });

  it('names the part of a month at its ends', () => {
    const span = { from: '2026-06-05', to: '2026-08-12' };
    expect(partSaid('2026-06', span)).toBe('5 to 30 June');
    expect(partSaid('2026-07', span)).toBeNull();
    expect(partSaid('2026-08', span)).toBe('1 to 12 August');
  });
});
