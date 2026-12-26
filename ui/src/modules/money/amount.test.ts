import { describe, expect, it } from 'vitest';
import { parseAmount } from './amount';

describe('an amount as typed', () => {
  it.each([
    ['1000', 1000],
    ['1,000', 1000],
    ['1,000.50', 1000.5],
    ['1000.5', 1000.5],
    ['12,50', 12.5],
    [' 7 ', 7],
  ])('reads %s', (text, value) => {
    expect(parseAmount(text)).toBe(value);
  });

  it.each([
    '1000000.01',
    '2,000,000',
    '1,0000',
    '1.000',
    '1.000,50',
    '12,5',
    '1,000,50',
    '1e3',
    '-5',
    '5.',
    'ten',
    '',
  ])('refuses %s', (text) => {
    expect(parseAmount(text)).toBeNull();
  });
});
