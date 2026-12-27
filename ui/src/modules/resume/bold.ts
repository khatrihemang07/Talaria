/**
 * A line's **bold** words, edited as plain text: what is bold is kept beside the words, and written
 * back as marks.
 */
export type Line = { text: string; bold: [start: number, end: number][] };

export function parse(marked: string): Line {
  const parts = marked.split('**');
  // A mark with no partner is only two stars.
  if (parts.length % 2 === 0) parts.push(`${parts.splice(-2).join('**')}`);
  const line: Line = { text: '', bold: [] };
  for (const [i, part] of parts.entries()) {
    if (i % 2 && part) line.bold.push([line.text.length, line.text.length + part.length]);
    line.text += part;
  }
  return line;
}

export function marked({ text, bold }: Line): string {
  let out = '';
  let at = 0;
  for (const [start, end] of bold) {
    out += `${text.slice(at, start)}**${text.slice(start, end)}**`;
    at = end;
  }
  return out + text.slice(at);
}

/** The same bold words after the text has been typed in. */
export function retype(line: Line, text: string): Line {
  const old = line.text;
  let head = 0;
  while (head < old.length && head < text.length && old[head] === text[head]) head++;
  let tail = 0;
  while (
    tail < old.length - head &&
    tail < text.length - head &&
    old[old.length - 1 - tail] === text[text.length - 1 - tail]
  )
    tail++;
  const moved = (at: number, end: boolean) => {
    if (at < head || (at === head && end)) return at;
    if (at >= old.length - tail) return at + text.length - old.length;
    return end ? text.length - tail : head;
  };
  const bold = line.bold
    .map(([s, e]): [number, number] => [moved(s, false), moved(e, true)])
    .filter(([s, e]) => e > s);
  return { text, bold };
}

/** Makes the selection bold, or plain if all of it already is. */
export function toggle({ text, bold }: Line, start: number, end: number): Line {
  if (end <= start) return { text, bold };
  const on = new Array<boolean>(text.length).fill(false);
  for (const [s, e] of bold) on.fill(true, s, e);
  const all = on.slice(start, end).every(Boolean);
  on.fill(!all, start, end);
  const next: Line['bold'] = [];
  for (let i = 0; i < on.length; i++) {
    if (!on[i]) continue;
    const from = i;
    while (on[i]) i++;
    next.push([from, i]);
  }
  return { text, bold: next };
}
