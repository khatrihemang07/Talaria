import { describe, expect, it } from 'vitest';
import { chartPlace, labelShift } from './chart-place';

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

describe('the label over the chosen column', () => {
  // Five columns of 48 in view from the third on; a label wider than its column.
  const view = { from: 96, to: 336, width: 70 };

  it('stays where it is while it fits', () => {
    expect(labelShift({ ...view, centre: 216 })).toBe(0);
  });

  it('is moved in from either edge until it is whole', () => {
    expect(labelShift({ ...view, centre: 120 })).toBe(96 - (120 - 35));
    expect(labelShift({ ...view, centre: 312 })).toBe(336 - (312 + 35));
  });

  it('is left with a column that is out of view, not dragged in', () => {
    expect(labelShift({ ...view, centre: 40 })).toBe(0);
    expect(labelShift({ ...view, centre: 360 })).toBe(0);
  });
});
