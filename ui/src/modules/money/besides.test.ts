import { describe, expect, it } from 'vitest';
import { besideSaid } from './format';

const categories = [
  { id: 'loans', name: 'Loans' },
  { id: 'investments', name: 'Investments' },
  { id: 'family', name: 'Family' },
];
const share = (category: string, amount: number) => ({ category, amount });

describe('a month’s sum told apart', () => {
  it('names only what is there', () => {
    const month = { spent: 100000, beside: [share('loans', 25000), share('investments', 0)] };
    expect(besideSaid(125000, month, categories)).toBe('₹1,000 spent, ₹250 loans');
    expect(besideSaid(25000, { ...month, spent: 0 }, categories)).toBe('₹250 loans');
  });

  it('names every category that does not count, as the user wrote theirs', () => {
    const beside = [share('loans', 100), share('investments', 100), share('family', 100)];
    expect(besideSaid(1300, { spent: 1000, beside }, categories)).toBe(
      '₹10 spent, ₹3 loans, investments and Family',
    );
  });

  it('says nothing where all was spent, or the figures do not add up to the sum', () => {
    expect(besideSaid(1000, { spent: 1000, beside: [] }, categories)).toBe('');
    expect(besideSaid(1500, { spent: 1000, beside: [share('loans', 400)] }, categories)).toBe('');
  });
});
