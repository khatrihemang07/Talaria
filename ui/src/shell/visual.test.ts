import { screen, waitFor } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import { type FakeOptions, fakeEngine } from '../test/fake-engine';
import { dialog, mailInDialog, renderApp as renderReal, waitingList } from '../test/render';
import { type Box, scene } from './landscape';

/** Mail's items are the dialog's sample here. */
const renderApp = (options: FakeOptions = {}, width = 1440, engine = fakeEngine(options)) =>
  renderReal(options, width, engine, mailInDialog);

describe('a toast while a sheet is open on a phone', () => {
  it('sits in the sheet, directly above its footer, and in one place only', async () => {
    const { user } = await renderApp({}, 390);
    await user.click(waitingList().getByRole('button', { name: /^Reply to Ada Vale/ }));
    await user.click(screen.getByRole('button', { name: 'Archive' }));

    const undo = await screen.findByRole('button', { name: 'Undo' });
    await waitFor(() => expect(dialog().contains(undo)).toBe(true));
    expect(undo.closest('.toasts')?.nextElementSibling?.classList.contains('mf')).toBe(true);
    expect(screen.getAllByText('Archived Ada Vale.')).toHaveLength(1);

    await user.keyboard('{Escape}');
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    expect(screen.getAllByText('Archived Ada Vale.')).toHaveLength(1);
  });
});

describe('the sun', () => {
  const input = { width: 1208, height: 324, low: 233, high: 84, from: 435, phone: false };
  const clear = (sun: { x: number; y: number; r: number }, box: Box) => {
    const dx = sun.x - Math.max(box.left, Math.min(sun.x, box.right));
    const dy = sun.y - Math.max(box.top, Math.min(sun.y, box.bottom));
    return Math.hypot(dx, dy) > sun.r;
  };

  it('stays where the design puts it when nothing is there', () => {
    expect(scene(input).sun).toEqual(scene({ ...input, avoid: [] }).sun);
  });

  it.each([400, 860, 1100, 1190])('keeps clear of words reaching %d', (right) => {
    const words = { left: 86, top: 72, right, bottom: 116 };
    const { sun } = scene({ ...input, avoid: [words] });
    expect(sun).not.toBeNull();
    expect(clear(sun!, words)).toBe(true);
    expect(sun!.x + sun!.r).toBeLessThanOrEqual(input.width);
    expect(sun!.y + sun!.r).toBeLessThanOrEqual(input.height);
  });

  // This edge plus the sun's reach, less the reach again, rounds to a hair under the edge.
  it('does not stall on words that end at a fraction of a pixel', () => {
    const words = { left: 300, top: 20, right: 486.04, bottom: 90 };
    const { sun } = scene({ ...input, width: 700, height: 100, high: 40, avoid: [words] });
    expect(clear(sun!, words)).toBe(true);
  });
});
