import { screen, within } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import { places, renderApp } from '../test/render';

/** The rows of a section that sit outside its card, and the heading if it sits inside. */
function strays(section: HTMLElement) {
  return [
    ...[...section.querySelectorAll('.row, .up, .quiet')].filter((el) => !el.closest('.list')),
    ...section.querySelectorAll('.list h2'),
  ];
}

describe('lists on a phone', () => {
  it('put the rows of each Home section in one card, under its heading', async () => {
    await renderApp({ fresh: true, past: true }, 390);
    for (const name of ['New mail', 'Coming up', 'Activity']) {
      const section = screen.getByRole('region', { name });
      expect(section.querySelectorAll('.list')).toHaveLength(1);
      expect(strays(section)).toEqual([]);
    }
    const activity = screen.getByRole('region', { name: 'Activity' });
    const undo = within(activity).getAllByRole('button', { name: /^Undo:/ })[0]!;
    expect(undo.closest('.list')).not.toBeNull();
  });

  it('put the rows of each module section in one card', async () => {
    const { user } = await renderApp({}, 390);
    await user.click(within(places()).getByRole('button', { name: 'Mail' }));
    const sections = [...document.querySelectorAll<HTMLElement>('#col section')];
    expect(sections.length).toBeGreaterThan(0);
    for (const section of sections) {
      expect(section.querySelectorAll('.list').length).toBeLessThanOrEqual(1);
      expect(strays(section)).toEqual([]);
    }
  });
});
