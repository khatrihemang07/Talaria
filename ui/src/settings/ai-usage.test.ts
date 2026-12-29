/** The usage chart's columns. Days and months with nothing are there, so that gaps are honest. */
import { describe, expect, it } from 'vitest';
import type { AiTotals, AiUsageDay } from '../lib/client/bindings';
import { chartColumns, columnWidth } from './ai-usage';

const day = (
  date: string,
  module: string | null = 'mail',
  usd: number | null = 0.5,
): AiUsageDay => ({
  date,
  module,
  name: module === null ? 'Talaria' : 'Mail',
  total: {
    requests: 1,
    failed: 0,
    tokensIn: 100,
    tokensOut: 20,
    usd,
    noCost: usd === null ? 1 : 0,
  } as AiTotals,
});
const keys = (chart: ReturnType<typeof chartColumns>) => chart.columns.map((c) => c.key);

describe('the columns of the usage chart', () => {
  it('runs this month from its first day to today', () => {
    const chart = chartColumns([day('2026-12-03')], 'month', '2026-12-05');
    expect(chart.monthly).toBe(false);
    expect(keys(chart)).toEqual([
      '2026-12-01',
      '2026-12-02',
      '2026-12-03',
      '2026-12-04',
      '2026-12-05',
    ]);
    expect(chart.columns[2]!.parts).toEqual([
      { module: 'mail', name: 'Mail', requests: 1, usd: 0.5, tokens: 120, noCost: 0 },
    ]);
    expect(chart.columns[0]!.parts).toEqual([]);
  });

  it('runs all time by day while it spans 31 days or fewer', () => {
    const chart = chartColumns([day('2026-11-26'), day('2026-12-20')], 'all', '2026-12-26');
    expect(chart.monthly).toBe(false);
    expect(keys(chart)).toHaveLength(31);
    expect(keys(chart)[0]).toBe('2026-11-26');
    expect(keys(chart).at(-1)).toBe('2026-12-26');
  });

  it('goes by month past 31 days, adding the days of a month up for each module', () => {
    const chart = chartColumns(
      [
        day('2026-10-30'),
        day('2026-12-01'),
        day('2026-12-02', 'mail', null),
        day('2026-12-02', null, 0.25),
      ],
      'all',
      '2026-12-26',
    );
    expect(chart.monthly).toBe(true);
    expect(keys(chart)).toEqual(['2026-10', '2026-11', '2026-12']);
    expect(chart.columns[1]!.parts).toEqual([]);
    expect(chart.columns[2]!.parts).toEqual([
      { module: 'mail', name: 'Mail', requests: 2, usd: 0.5, tokens: 240, noCost: 1 },
      { module: null, name: 'Talaria', requests: 1, usd: 0.25, tokens: 120, noCost: 0 },
    ]);
  });

  it('has no columns with no days', () => {
    expect(chartColumns([], 'all', '2026-12-26').columns).toEqual([]);
  });
});

describe('the width of a column', () => {
  it('is left to the layout while all fit', () => {
    expect(columnWidth({ room: 310, least: 10, count: 31 })).toBeNull();
    expect(columnWidth({ room: 0, least: 44, count: 31 })).toBeNull();
  });

  it('fills the room with whole columns once they slide', () => {
    expect(columnWidth({ room: 310, least: 44, count: 26 })).toBeCloseTo(310 / 7);
    expect(columnWidth({ room: 30, least: 44, count: 26 })).toBe(30);
  });
});
