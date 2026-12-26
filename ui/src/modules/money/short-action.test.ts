import { describe, expect, it } from 'vitest';
import { money } from '.';

describe("Transactions' row button on a phone", () => {
  it('is cut to "File", as in the approved design', () => {
    expect(money.shortAction?.('File as Eating out')).toBe('File');
    expect(money.shortAction?.('Categorise')).toBe('Categorise');
  });
});
