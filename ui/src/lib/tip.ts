/**
 * The one tooltip for the charts. A mouse shows it over a mark, the keyboard on the focused one
 * and a finger by touching it, until something else is touched, the page moves or Escape.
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
  document.removeEventListener('keydown', escaped, true);
}

/** Escape takes the tip and nothing more: what was to close on it sees that it is spoken for. */
function escaped(event: KeyboardEvent) {
  if (event.key !== 'Escape') return;
  event.preventDefault();
  hideTip();
}

function outside(event: Event) {
  if (!owner?.contains(event.target as Node)) hideTip();
}

/** Where the tip is to stand, when that is not beside its mark: a point of a chart. */
export type Where = { x: number; y: number; within?: { left: number; right: number } };

export function showTip(target: Element, tip: Tip, where?: Where) {
  hideTip();
  owner = target;
  box = document.createElement('div');
  box.className = 'tx-tip';
  box.setAttribute('role', 'tooltip');
  box.append(line('div', 'tx-tip-title', tip.title), line('b', '', tip.value));
  const coloured = tip.rows?.some((row) => row.colour);
  for (const row of tip.rows ?? []) {
    const item = line('div', 'tx-tip-row', '');
    if (coloured) {
      // One with no colour keeps the room, so that the names stay in line.
      const swatch = line('i', '', '');
      if (row.colour) swatch.style.background = row.colour;
      else swatch.style.visibility = 'hidden';
      item.append(swatch);
    }
    item.append(line('span', '', row.name), line('b', '', row.value));
    box.append(item);
  }
  // No wider than its room, which large words would take it past: its lines then wrap.
  const room = where?.within ? where.within.right - where.within.left : 0;
  const widest = Math.min(room || window.innerWidth - 16, window.innerWidth - 16);
  box.style.maxWidth = `${widest}px`;
  document.body.append(box);
  const at = where
    ? { left: where.x, right: where.x, top: where.y, width: 0 }
    : target.getBoundingClientRect();
  const { offsetWidth: w, offsetHeight: h } = box;
  let x = at.right + 8;
  let y = at.top + 8;
  const within = where?.within;
  if (within && within.right > within.left) {
    // Beside the point, else on its other side, else as far in as it goes.
    if (x + w > within.right) x = at.left - w - 8;
    x = Math.max(within.left, Math.min(x, within.right - w));
  } else if (x + w > window.innerWidth - 8) x = at.left - w - 8;
  if (x < 8 && !where) {
    x = Math.max(8, Math.min(at.left + at.width / 2 - w / 2, window.innerWidth - w - 8));
    y = at.top - h - 8;
  }
  // On the screen, whatever stood in the way.
  x = Math.max(8, Math.min(x, window.innerWidth - w - 8));
  box.style.left = `${x}px`;
  box.style.top = `${Math.max(8, Math.min(y, window.innerHeight - h - 8))}px`;
  document.addEventListener('pointerdown', outside, true);
  document.addEventListener('scroll', hideTip, true);
  document.addEventListener('keydown', escaped, true);
}

/** `{@attach tip(() => ({ ... }))}` on a mark. */
export const tip = (read: () => Tip) => (node: HTMLElement) => {
  const over = (e: PointerEvent) => {
    if (e.pointerType === 'mouse') showTip(node, read());
  };
  const leave = (e: PointerEvent) => {
    if (e.pointerType === 'mouse') hideTip();
  };
  const touched = (e: PointerEvent) => {
    if (e.pointerType === 'touch') showTip(node, read());
  };
  let coming = 0;
  const focus = () => {
    // After the frame: focusing may scroll the mark into sight, which would take the tip away.
    if (node.matches(':focus-visible')) coming = requestAnimationFrame(() => showTip(node, read()));
  };
  const blur = () => {
    cancelAnimationFrame(coming);
    hideTip();
  };
  node.addEventListener('pointerenter', over);
  node.addEventListener('pointerleave', leave);
  node.addEventListener('pointerup', touched);
  node.addEventListener('focus', focus);
  node.addEventListener('blur', blur);
  return () => {
    node.removeEventListener('pointerenter', over);
    node.removeEventListener('pointerleave', leave);
    node.removeEventListener('pointerup', touched);
    node.removeEventListener('focus', focus);
    node.removeEventListener('blur', blur);
    cancelAnimationFrame(coming);
    if (owner === node) hideTip();
  };
};
