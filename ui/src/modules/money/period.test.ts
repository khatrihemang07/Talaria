/** The period control by itself: kinds, arrows, Today, and From and To typed or chosen. */
import { render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import type { PanelSpec, ScreenHost } from '../../lib/modules/types';
import Period from './Period.svelte';

function dates(from = '2026-06-01', to = '2026-11-30') {
  const ondates = vi.fn();
  const panel = vi.fn((_: PanelSpec) => {});
  const host = { now: { date: '2026-12-26', time: '10:00' }, panel } as unknown as ScreenHost;
  const view = render(Period, { from, to, host, ondates });
  const field = (name: string) => screen.getByRole('textbox', { name }) as HTMLInputElement;
  return { user: userEvent.setup(), ondates, panel, view, field };
}

describe('a period', () => {
  it('offers its kinds, arrows only where there is something that way, and Today where given', async () => {
    const user = userEvent.setup();
    const onkind = vi.fn();
    const onlater = vi.fn();
    const ontoday = vi.fn();
    render(Period, {
      kinds: [
        { value: 'three', label: 'Last 3 months' },
        { value: 'six', label: 'Last 6 months' },
      ],
      kind: 'six',
      onkind,
      label: 'June to 26 December 2026',
      onlater,
      ontoday,
    });
    const kinds = screen.getByRole('radiogroup', { name: 'Period' });
    await user.click(within(kinds).getByRole('radio', { name: 'Last 3 months' }));
    expect(onkind).toHaveBeenCalledWith('three');
    expect(screen.getByText('June to 26 December 2026')).toBeTruthy();
    const before = screen.getByRole('button', { name: 'Period before' });
    expect(before.getAttribute('aria-disabled')).toBe('true');
    await user.click(screen.getByRole('button', { name: 'Period after' }));
    expect(onlater).toHaveBeenCalled();
    await user.click(screen.getByRole('button', { name: 'Today' }));
    expect(ontoday).toHaveBeenCalled();
    // No dates are asked for unless they are wanted.
    expect(screen.queryByRole('textbox')).toBeNull();
  });

  it('shows each end in the coarse form, and the days under them', () => {
    const { field } = dates('2026-05-01', '2027-12-31');
    expect(field('From').value).toBe('May 2026');
    expect(field('To').value).toBe('2027');
    expect(screen.getByText('1 May 2026 to 31 December 2027')).toBeTruthy();
  });

  it('applies what is typed on Enter and on leaving the field', async () => {
    const { user, ondates, field } = dates();
    await user.clear(field('From'));
    await user.type(field('From'), 'may 2026{Enter}');
    expect(ondates).toHaveBeenLastCalledWith('2026-05-01', '2026-11-30');
    expect(field('From').value).toBe('May 2026');
    await user.clear(field('To'));
    await user.type(field('To'), '31 June 2027');
    await user.tab();
    expect(ondates).toHaveBeenLastCalledWith('2026-06-01', '2027-06-30');
  });

  it('moves the other end where To would be before From', async () => {
    const { user, ondates, field } = dates();
    await user.clear(field('To'));
    await user.type(field('To'), '2025{Enter}');
    expect(ondates).toHaveBeenLastCalledWith('2025-01-01', '2025-12-31');
    expect(field('From').value).toBe('2025');
  });

  it.each([
    ['soon', 'Not a date. Try “may 2026”, “12/6/26” or “2027”.'],
    ['', 'Choose a From and a To date.'],
    ['2000', 'Choose ten years or less.'],
  ])('keeps "%s" in its field and says why not', async (typed, why) => {
    const { user, ondates, field } = dates();
    await user.clear(field('From'));
    if (typed) await user.type(field('From'), typed);
    await user.tab();
    expect(screen.getByRole('alert').textContent).toBe(why);
    expect(field('From').value).toBe(typed);
    expect(field('From').getAttribute('aria-invalid')).toBe('true');
    expect(ondates).not.toHaveBeenCalled();
  });

  it('puts a field back on Escape, and opens its columns', async () => {
    const { user, field, panel } = dates();
    await user.type(field('From'), 'x');
    await user.keyboard('{Escape}');
    expect(field('From').value).toBe('June 2026');
    await user.click(screen.getByRole('button', { name: 'Choose To' }));
    expect(panel.mock.calls[0]![0]).toMatchObject({ kind: 'menu', label: 'To' });
  });
});
