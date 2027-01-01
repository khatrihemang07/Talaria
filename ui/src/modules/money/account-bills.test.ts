import { render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { expect, it } from 'vitest';
import AccountBills from './AccountBills.svelte';
import type { MoneyBill } from './types';

const bill = (day: string, paid: number, paidOn: string | null = null, cards = ['Gold']) =>
  ({ day, cards, amount: 1000_00, paid, paidOn }) satisfies MoneyBill;
const show = (bills: MoneyBill[]) => {
  render(AccountBills, { bills, today: '2026-12-26', pick: () => {} });
  return within(screen.getByRole('region', { name: 'Bills' }));
};

it('says what is open only of a bill no newer one of its cards took over', () => {
  const bills = show([
    bill('2026-12-17', 400_00),
    bill('2026-12-10', 0, null, ['Fuel']),
    bill('2026-11-17', 400_00),
    bill('2026-10-17', 0),
    bill('2026-09-17', 1000_00, '2026-10-02'),
  ]);
  const said = bills
    .getAllByRole('button')
    .map((b) => b.querySelector('.tx-sum small')?.textContent);
  expect(said).toEqual([
    '₹600 still open',
    '₹1,000 still open',
    '₹400 paid before the next bill',
    'Went onto the next bill',
    'Paid 2 October',
  ]);
});

it('shows the newest six, and the rest when asked', async () => {
  const months = ['12', '11', '10', '09', '08', '07', '06', '05'];
  const bills = show(months.map((m) => bill(`2026-${m}-17`, 1000_00, `2026-${m}-20`)));
  expect(bills.queryByText(/17 May/)).toBeNull();
  await userEvent.click(bills.getByRole('button', { name: 'Show all 8' }));
  expect(bills.getByText(/17 May/)).toBeTruthy();
});
