/** The period control's parts that no screen uses yet: kinds, and a label between arrows. */
import { render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import Period from './Period.svelte';

describe('a period', () => {
  it('offers its kinds, and arrows only where there is something that way', async () => {
    const user = userEvent.setup();
    const onkind = vi.fn();
    const onlater = vi.fn();
    render(Period, {
      kinds: [
        { value: 'three', label: '3 months' },
        { value: 'six', label: '6 months' },
      ],
      kind: 'six',
      onkind,
      label: 'June to November 2026',
      onlater,
    });
    const kinds = screen.getByRole('radiogroup', { name: 'Period' });
    await user.click(within(kinds).getByRole('radio', { name: '3 months' }));
    expect(onkind).toHaveBeenCalledWith('three');
    expect(screen.getByText('June to November 2026')).toBeTruthy();
    const before = screen.getByRole('button', { name: 'Period before' });
    expect(before.getAttribute('aria-disabled')).toBe('true');
    await user.click(screen.getByRole('button', { name: 'Period after' }));
    expect(onlater).toHaveBeenCalled();
    // No dates are asked for unless they are wanted.
    expect(screen.queryByLabelText('From')).toBeNull();
  });
});
