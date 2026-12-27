import { describe, expect, it } from 'vitest';
import { chartPlace } from './chart-place';

/** Twelve months, five of them in view, each 60 wide. */
const at = { fit: 5, wide: 60, scrolled: 120 };

describe('where the chart is scrolled to', () => {
  it('opens on whole columns, the month shown second from the right', () => {
    expect(chartPlace({ ...at, month: 8, fresh: true })).toBe(5 * 60);
    expect(chartPlace({ ...at, month: 11, fresh: true })).toBe(7 * 60);
    expect(chartPlace({ ...at, month: 0, fresh: true })).toBe(0);
  });

  it('keeps its place when a month in view is pressed', () => {
    expect(chartPlace({ ...at, month: 2, fresh: false })).toBe(120);
    expect(chartPlace({ ...at, month: 6, fresh: false })).toBe(120);
  });

  it('moves no further than to bring a month into view', () => {
    expect(chartPlace({ ...at, month: 0, fresh: false })).toBe(0);
    expect(chartPlace({ ...at, month: 9, fresh: false })).toBe(5 * 60);
  });
});
