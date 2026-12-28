/** The charts' tooltip: what takes it away, and what must not. */
import { afterEach, describe, expect, it, vi } from 'vitest';
import { hideTip, showTip, tip } from './tip';

const frames = () => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
const shown = () => document.querySelector('[role="tooltip"]');

function mark() {
  const node = document.createElement('button');
  // jsdom cannot say how the focus came.
  vi.spyOn(node, 'matches').mockReturnValue(true);
  document.body.append(node);
  const off = tip(() => ({ title: 'Tuesday', value: '$1.00' }))(node);
  return {
    node,
    off: () => {
      off();
      node.remove();
    },
  };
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

describe('a tooltip’s swatches', () => {
  afterEach(hideTip);
  const swatches = (rows: { name: string; value: string; colour?: string }[]) => {
    showTip(document.body, { title: 'Tuesday', value: '$1.00', rows });
    return [...document.querySelectorAll<HTMLElement>('.tx-tip-row i')].map(
      (i) => i.style.visibility || i.style.background,
    );
  };

  it('are not drawn for a row with no colour, which keeps its place among those that have', () => {
    expect(
      swatches([
        { name: 'Mail', value: '$1.00', colour: 'var(--use-1)' },
        { name: '1 with no known cost', value: '' },
      ]),
    ).toEqual(['var(--use-1)', 'hidden']);
  });

  it('take no room where no row has a colour', () => {
    expect(swatches([{ name: 'Money in', value: '$1.00', colour: '' }])).toEqual([]);
  });
});
