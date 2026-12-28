/** The rows of "Balance of each account", apart from any screen. */
import { describe, expect, it } from 'vitest';
import { courses, movedSaid, movedSince } from './account-courses';
import type { MoneyAnalysis } from './types';

const net = (day: string, amount: number | null, incomplete = false) => ({
  day,
  amount,
  incomplete,
});
const data: Pick<MoneyAnalysis, 'net' | 'accounts'> = {
  net: [net('2026-10-31', null), net('2026-11-15', 1_000_00), net('2026-11-30', 5_000_00, true)],
  accounts: [
    {
      id: 'b',
      name: 'Harbour Bank',
      kind: 'bank',
      endings: ['4021'],
      asOf: '2026-11-15',
      old: false,
      amounts: [null, 1_000_00, 1_050_00],
    },
    {
      id: 'c',
      name: 'Harbour Card and Travel Card',
      kind: 'card',
      endings: ['5310', null],
      asOf: null,
      old: false,
      amounts: [9_000_00, 7_000_00, 5_900_00],
    },
    {
      id: 'l',
      name: 'Northway Loan',
      kind: 'loan',
      endings: ['2290'],
      asOf: null,
      old: false,
      amounts: [null, null, 2_000_00],
    },
  ],
};

describe('the course of each account', () => {
  const [all, bank, card, loan] = courses(data);

  it('has Net balance first, then each account with its amount at the end', () => {
    expect([all, bank, card, loan].map((c) => [c!.of, c!.name, c!.amount])).toEqual([
      ['', 'Net balance', '₹5,000'],
      ['b', 'Harbour Bank', '₹1,050'],
      ['c', 'Harbour Card and Travel Card', '₹5,900 owed'],
      ['l', 'Northway Loan', '₹2,000 owed'],
    ]);
    expect([bank!.ends, card!.ends]).toEqual(['··\u00a04021', '··\u00a05310']);
    expect(card!.spoken).toBe('ending 5310');
  });

  it('says the change since the first known amount, and nothing where there is one alone', () => {
    expect([all!.moved, bank!.moved, card!.moved, loan!.moved]).toEqual([
      4_000_00,
      50_00,
      -3_100_00,
      null,
    ]);
    expect([4_000_00, 50_00, -3_100_00].map(movedSaid)).toEqual([
      '₹4,000 more',
      'about the same',
      '₹3,100 less',
    ]);
    expect(movedSince(99_99, '31 May')).toBe('about the same as on 31 May');
    expect(movedSince(-3_100_00, '31 May')).toBe('₹3,100 less than on 31 May');
  });

  it('draws no line where nothing is known, and dashes what is carried forward', () => {
    expect(all!.spots[0]).toBeNull();
    expect(bank!.spots.map((s) => s?.dash)).toEqual([undefined, false, true]);
    expect(all!.spots[2]!.dash).toBe(true);
  });

  it('leaves Net balance out where no amount of it is known', () => {
    expect(courses({ net: [net('2026-11-30', null)], accounts: [] })).toEqual([]);
  });
});
