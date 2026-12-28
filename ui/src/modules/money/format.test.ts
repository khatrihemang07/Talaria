import { expect, test } from 'vitest';
import { besideSaid } from './format';

const categories = [{ id: 'loans', name: 'Loans' }];
const beside = [{ category: 'loans', amount: 2_500_000 }];

test('a month with more money back than spent keeps the plain sum', () => {
  expect(besideSaid(2_450_000, { spent: -50_000, beside }, categories)).toBe('');
});

test('a month with nothing spent names only its loans', () => {
  expect(besideSaid(2_500_000, { spent: 0, beside }, categories)).toBe('₹25,000 loans');
});
