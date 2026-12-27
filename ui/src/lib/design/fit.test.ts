import { describe, expect, it } from 'vitest';
import { shrinkToFit } from './fit';

/** A figure as wide as `wide`, in a room of `room` with no padding. */
function figure(wide: number, room: number) {
  const box = document.createElement('p');
  const words = document.createElement('span');
  box.append(words);
  document.body.append(box);
  Object.defineProperty(box, 'clientWidth', { get: () => room, configurable: true });
  Object.defineProperty(words, 'offsetWidth', {
    get: () => wide * (Number.parseFloat(words.style.fontSize || '100') / 100),
  });
  const done = shrinkToFit(words);
  return { words, done };
}

describe('a figure in less room than it takes', () => {
  it('is drawn small enough to be whole', () => {
    const { words, done } = figure(450, 300);
    expect(words.style.fontSize).toBe('66%');
    expect(words.offsetWidth).toBeLessThanOrEqual(300);
    done?.();
  });

  it('is left alone where it fits', () => {
    const { words, done } = figure(200, 300);
    expect(words.style.fontSize).toBe('');
    done?.();
  });
});
