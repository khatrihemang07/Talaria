/** What is typed for one end of a period, and which days it means. Every case is worked by hand. */
import { describe, expect, it } from 'vitest';
import { dayOf, givenOf, readEnd, said, settle, spanSaid } from './dates';

const today = '2026-12-26';
const days = (text: string) => {
  const end = readEnd(text, today);
  return end && [dayOf(end, 'from'), dayOf(end, 'to')];
};

describe('what is typed', () => {
  it.each([
    ['2027', '2027-01-01', '2027-12-31'],
    ['may 2026', '2026-05-01', '2026-05-31'],
    ['May', '2026-05-01', '2026-05-31'],
    ['sept 2025', '2025-09-01', '2025-09-30'],
    ['5/2026', '2026-05-01', '2026-05-31'],
    ['12/6/26', '2026-06-12', '2026-06-12'],
    ['12/06/2026', '2026-06-12', '2026-06-12'],
    ['12 June 2026', '2026-06-12', '2026-06-12'],
    ['12 jun', '2026-06-12', '2026-06-12'],
    ['2026-06-12', '2026-06-12', '2026-06-12'],
    ['  12  June, 2026 ', '2026-06-12', '2026-06-12'],
    // A day past the month's end is its last.
    ['31 June 2026', '2026-06-30', '2026-06-30'],
    ['29 Feb 2027', '2027-02-28', '2027-02-28'],
    ['29/2/2028', '2028-02-29', '2028-02-29'],
    ['feb 2028', '2028-02-01', '2028-02-29'],
    // Month first, ordinals, a comma and a year cut short by its mark.
    ['March 5, 2026', '2026-03-05', '2026-03-05'],
    ['5th march 26', '2026-03-05', '2026-03-05'],
    ['1st Jan', '2026-01-01', '2026-01-01'],
    ['2nd feb 2026', '2026-02-02', '2026-02-02'],
    ['june 23rd', '2026-06-23', '2026-06-23'],
    ['Mar 2026', '2026-03-01', '2026-03-31'],
    ["march '26", '2026-03-01', '2026-03-31'],
    ['march ’26', '2026-03-01', '2026-03-31'],
    ['June 12', '2026-06-12', '2026-06-12'],
    ['2000', '2000-01-01', '2000-12-31'],
    ['2100', '2100-01-01', '2100-12-31'],
  ])('reads "%s"', (text, from, to) => {
    expect(days(text)).toEqual([from, to]);
  });

  it.each([
    '',
    'soon',
    'ju 2026',
    'mayday',
    '1999',
    '2101',
    '13/2026',
    '0/6/26',
    '32/6/26',
    '1/13/26',
    '12/6',
    'June 2026 12',
    '5th',
    '2026-13-01',
    '12 June 26 extra',
  ])('takes "%s" for nothing', (text) => {
    expect(readEnd(text, today)).toBeNull();
  });
});

describe('a day already chosen', () => {
  it('is shown in the coarsest form that gives it', () => {
    expect(said(givenOf('2026-01-01', 'from'))).toBe('2026');
    expect(said(givenOf('2026-05-01', 'from'))).toBe('May 2026');
    expect(said(givenOf('2026-05-02', 'from'))).toBe('2 May 2026');
    expect(said(givenOf('2027-12-31', 'to'))).toBe('2027');
    expect(said(givenOf('2026-06-30', 'to'))).toBe('June 2026');
    expect(said(givenOf('2026-06-29', 'to'))).toBe('29 June 2026');
  });

  it('is said in full underneath', () => {
    expect(spanSaid('2026-05-01', '2027-12-31')).toBe('1 May 2026 to 31 December 2027');
    expect(spanSaid('2026-05-01', '')).toBe('From 1 May 2026');
    expect(spanSaid('', '2027-12-31')).toBe('Up to 31 December 2027');
    expect(spanSaid('', '')).toBe('');
  });
});

describe('To before From', () => {
  const may = { year: 2026, month: 5 };

  it('moves From to the To just chosen', () => {
    expect(settle(may, { year: 2025 }, 'to')).toEqual({ from: { year: 2025 }, to: { year: 2025 } });
  });

  it('moves To to the From just chosen', () => {
    expect(settle({ year: 2028 }, { year: 2027 }, 'from')).toEqual({
      from: { year: 2028 },
      to: { year: 2028 },
    });
  });

  it('leaves two ends that meet, and one alone', () => {
    // May to a day within May: nothing is the wrong way round.
    const within = { year: 2026, month: 5, day: 4 };
    expect(settle(may, within, 'to')).toEqual({ from: may, to: within });
    expect(settle(may, null, 'from')).toEqual({ from: may, to: null });
  });
});
