/** The charts' tooltip: what takes it away, and what must not. */
import { afterEach, describe, expect, it, vi } from 'vitest';
import { hideTip, tip } from './tip';

const frames = () => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
const shown = () => document.querySelector('[role="tooltip"]');

function mark() {
  const node = document.createElement('button');
  // jsdom cannot say how the focus came.
  vi.spyOn(node, 'matches').mockReturnValue(true);
  document.body.append(node);
  const off = tip(() => ({ title: 'Tuesday', value: '$1.00' }))(node);
  return { node, off: () => (off(), node.remove()) };
}
const pressEscape = (node: Element) => {
  const event = new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true });
  node.dispatchEvent(event);
  return event;
};

describe('the tooltip', () => {
  afterEach(hideTip);

  it('is there after the page scrolled to bring the focused mark into sight', async () => {
    const { node, off } = mark();
    node.focus();
    document.dispatchEvent(new Event('scroll'));
    await frames();
    expect(shown()).not.toBeNull();
    document.dispatchEvent(new Event('scroll'));
    expect(shown()).toBeNull();
    off();
  });

  it('does not come once its mark has lost the focus', async () => {
    const { node, off } = mark();
    node.focus();
    node.blur();
    await frames();
    expect(shown()).toBeNull();
    off();
  });

  it('takes Escape for itself, and only while it is open', async () => {
    const { node, off } = mark();
    node.focus();
    await frames();
    expect(pressEscape(node).defaultPrevented).toBe(true);
    expect(shown()).toBeNull();
    expect(pressEscape(node).defaultPrevented).toBe(false);
    off();
  });
});
