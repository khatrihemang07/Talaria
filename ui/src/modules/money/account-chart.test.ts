/** The balance line of Accounts and of an account's page stands on nothing. */
import { describe, expect, it } from 'vitest';
import { balanceDrawn } from './chart-line';

const course = [
  { day: '2026-01-31', amount: 300_000_00, incomplete: false, estimated: false, afterCards: null },
  { day: '2026-02-28', amount: 500_000_00, incomplete: false, estimated: false, afterCards: null },
];
const of = { from: '2026-01-31', to: '2026-02-28', owed: false, today: '2026-02-28' };
const size = { width: 400, zoom: 1, phone: false };

describe('a line that stands on nothing', () => {
  it('starts its scale at zero, fills the ground under it and is lower', () => {
    const drawn = balanceDrawn(course, { ...of, zero: true, tall: 200 }, size);
    expect(drawn.grid[0]).toMatchObject({ label: '₹0', zero: true });
    expect(drawn.note).toBe('');
    expect(drawn.areas.map((a) => a.cls)).toEqual(['under']);
    expect(drawn.height).toBe(200);
  });
});
