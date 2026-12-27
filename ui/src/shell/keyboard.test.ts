/** Whether a screen's keyboard is up, told from what is left to see. */
import { describe, expect, it } from 'vitest';
import { trackKeyboard } from './host';

describe('the keyboard', () => {
  it('is up while the page is much shorter than it has been at this width', () => {
    const listeners: (() => void)[] = [];
    const view = {
      height: 800,
      offsetTop: 0,
      addEventListener: (_: string, f: () => void) => listeners.push(f),
      removeEventListener: () => {},
    };
    const win = {
      innerHeight: 800,
      innerWidth: 390,
      visualViewport: view,
      document,
      addEventListener: () => {},
      removeEventListener: () => {},
    };
    const stop = trackKeyboard(win as unknown as Window);
    const up = () => document.documentElement.hasAttribute('data-keyboard');
    const to = (height: number, inner = height) => {
      view.height = height;
      win.innerHeight = inner;
      for (const f of listeners) f();
    };
    expect(up()).toBe(false);
    // Android shrinks the page itself; a browser leaves it and shrinks what is seen.
    to(450);
    expect(up()).toBe(true);
    to(800);
    expect(up()).toBe(false);
    to(450, 800);
    expect(up()).toBe(true);
    stop();
  });
});
