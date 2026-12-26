import { screen, waitFor } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import { renderApp } from '../test/render';

const separator = () => screen.getByRole('separator', { name: 'Sidebar width' });
const width = () => separator().getAttribute('aria-valuenow');

describe('the sidebar', () => {
  it('is sized from the keyboard, between its limits and down to a rail', async () => {
    const { user, engine } = await renderApp();
    separator().focus();
    expect(width()).toBe('232');

    await user.keyboard('{ArrowRight}');
    expect(width()).toBe('248');
    await user.keyboard('{End}');
    expect(width()).toBe('340');
    await user.keyboard('{Home}');
    expect(width()).toBe('64');
    expect(screen.getByRole('button', { name: 'Expand sidebar' })).toBeTruthy();
    await user.keyboard('{ArrowRight}');
    expect(width()).toBe('200');
    await user.keyboard('{ArrowLeft}');
    expect(width()).toBe('64');
    await waitFor(() => expect(engine.settings.sidebarCollapsed).toBe(true));
  });

  it('snaps to the rail when dragged narrow, and double-click resets it', async () => {
    const { user } = await renderApp();
    const edge = separator();
    const pointer = (type: string, x: number) =>
      edge.dispatchEvent(new MouseEvent(type, { clientX: x, bubbles: true }));
    pointer('pointerdown', 232);
    pointer('pointermove', 120);
    pointer('pointerup', 120);
    await waitFor(() => expect(width()).toBe('64'));

    await user.dblClick(edge);
    await waitFor(() => expect(width()).toBe('232'));
  });

  it('toggles with [', async () => {
    const { user } = await renderApp();
    await user.keyboard('[[');
    await waitFor(() => expect(width()).toBe('64'));
  });
});
