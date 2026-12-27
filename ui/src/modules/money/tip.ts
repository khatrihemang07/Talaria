/**
 * The one tooltip for the charts. A mouse shows it over a mark, the keyboard on the focused one
 * and a finger by touching it, until something else is touched or the page moves.
 */
export type Tip = {
  title: string;
  value: string;
  rows?: { name: string; value: string; colour?: string }[];
};

let box: HTMLElement | null = null;
let owner: Element | null = null;

const line = (tag: string, name: string, text: string) => {
  const el = document.createElement(tag);
  el.className = name;
  el.textContent = text;
  return el;
};

export function hideTip() {
  box?.remove();
  box = null;
  owner = null;
  document.removeEventListener('pointerdown', outside, true);
  document.removeEventListener('scroll', hideTip, true);
}

function outside(event: Event) {
  if (!owner?.contains(event.target as Node)) hideTip();
}

function show(target: Element, tip: Tip) {
  hideTip();
  owner = target;
  box = document.createElement('div');
  box.className = 'tx-tip';
  box.setAttribute('role', 'tooltip');
  box.append(line('div', 'tx-tip-title', tip.title), line('b', '', tip.value));
  for (const row of tip.rows ?? []) {
    const item = line('div', 'tx-tip-row', '');
    const swatch = line('i', '', '');
    if (row.colour) swatch.style.background = row.colour;
    item.append(swatch, line('span', '', row.name), line('b', '', row.value));
    box.append(item);
  }
  document.body.append(box);
  const at = target.getBoundingClientRect();
  const { offsetWidth: w, offsetHeight: h } = box;
  let x = at.right + 8;
  let y = at.top + 8;
  if (x + w > window.innerWidth - 8) x = at.left - w - 8;
  if (x < 8) {
    x = Math.max(8, Math.min(at.left + at.width / 2 - w / 2, window.innerWidth - w - 8));
    y = at.top - h - 8;
  }
  box.style.left = `${x}px`;
  box.style.top = `${Math.max(8, Math.min(y, window.innerHeight - h - 8))}px`;
  document.addEventListener('pointerdown', outside, true);
  document.addEventListener('scroll', hideTip, true);
}

/** `{@attach tip(() => ({ ... }))}` on a mark. */
export const tip = (read: () => Tip) => (node: HTMLElement) => {
  const over = (e: PointerEvent) => {
    if (e.pointerType === 'mouse') show(node, read());
  };
  const leave = (e: PointerEvent) => {
    if (e.pointerType === 'mouse') hideTip();
  };
  const touched = (e: PointerEvent) => {
    if (e.pointerType === 'touch') show(node, read());
  };
  const focus = () => {
    if (node.matches(':focus-visible')) show(node, read());
  };
  node.addEventListener('pointerenter', over);
  node.addEventListener('pointerleave', leave);
  node.addEventListener('pointerup', touched);
  node.addEventListener('focus', focus);
  node.addEventListener('blur', hideTip);
  return () => {
    node.removeEventListener('pointerenter', over);
    node.removeEventListener('pointerleave', leave);
    node.removeEventListener('pointerup', touched);
    node.removeEventListener('focus', focus);
    node.removeEventListener('blur', hideTip);
    if (owner === node) hideTip();
  };
};
