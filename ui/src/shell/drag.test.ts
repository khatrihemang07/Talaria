import { describe, expect, it } from 'vitest';
import { claim, closes, speed, turns } from './drag';

const at = (over: Partial<Parameters<typeof claim>[0]>) =>
  claim({ dx: 0, dy: 0, atTop: true, typing: false, paged: true, ...over });

describe('what a finger on a sheet is doing', () => {
  it('waits until it has moved far enough to tell', () => {
    expect(at({ dy: 5 })).toBeNull();
  });
  it('pulls the sheet down from its header, or from content that is at its top', () => {
    expect(at({ dy: 12, dx: 4 })).toBe('close');
  });
  it('leaves content that can still scroll up to scroll', () => {
    expect(at({ dy: 12, atTop: false })).toBe('leave');
  });
  it('leaves an upward drag to scroll', () => {
    expect(at({ dy: -12 })).toBe('leave');
  });
  it('turns the page when it goes sideways, wherever the content is', () => {
    expect(at({ dx: -14, dy: 6, atTop: false })).toBe('page');
  });
  it('has no pages to turn in a menu', () => {
    expect(at({ dx: -14, paged: false })).toBe('leave');
  });
  it('is never taken from a field being typed in', () => {
    expect(at({ dy: 14, typing: true })).toBe('leave');
    expect(at({ dx: 14, typing: true })).toBe('leave');
  });
});

describe('letting go', () => {
  it('closes on a quick flick, however short', () => {
    expect(closes({ distance: 40, speed: 0.9, height: 700 })).toBe(true);
  });
  it('closes once pulled past about a third', () => {
    expect(closes({ distance: 260, speed: 0, height: 700 })).toBe(true);
    expect(closes({ distance: 150, speed: 0, height: 700 })).toBe(false);
  });
  it('stays when the finger was on its way back up', () => {
    expect(closes({ distance: 300, speed: -0.6, height: 700 })).toBe(false);
  });
  it('turns to the next page leftwards and the previous rightwards', () => {
    expect(turns({ distance: -200, speed: 0, width: 390 })).toBe(1);
    expect(turns({ distance: 60, speed: 0.8, width: 390 })).toBe(-1);
    expect(turns({ distance: -60, speed: 0, width: 390 })).toBe(0);
    expect(turns({ distance: -200, speed: 0.8, width: 390 })).toBe(0);
  });
});

describe('speed', () => {
  it('is measured over the last moments only', () => {
    const trail = [
      { time: 0, at: 0 },
      { time: 400, at: 100 },
      { time: 450, at: 150 },
    ];
    expect(speed(trail, 455)).toBeCloseTo(1);
  });
  it('is nothing when the finger rested before letting go', () => {
    expect(
      speed(
        [
          { time: 0, at: 0 },
          { time: 50, at: 80 },
        ],
        400,
      ),
    ).toBe(0);
    expect(speed([], 0)).toBe(0);
  });
});
