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

/**
 * The same bold words after the text has been typed in. `selected` is what the typing replaced,
 * where something was selected; without it, what changed is told from the two texts. Words typed
 * inside bold ones are bold; words that take the place of more than that are plain.
 */
export function retype(line: Line, text: string, selected?: [number, number]): Line {
  const old = line.text;
  let [from, to] = selected ?? [0, 0];
  if (!selected) {
    while (from < old.length && from < text.length && old[from] === text[from]) from++;
    let tail = 0;
    while (
      tail < old.length - from &&
      tail < text.length - from &&
      old[old.length - 1 - tail] === text[text.length - 1 - tail]
    )
      tail++;
    to = old.length - tail;
  }
  const delta = text.length - old.length;
  const all = from === 0 && to === old.length;
  const bold = line.bold.flatMap(([s, e]): Line['bold'] => {
    if (to <= s) return [[s + delta, e + delta]];
    if (from >= e) return [[s, e]];
    if (from >= s && to <= e && !all) return [[s, e + delta]];
    // More than the bold was replaced: only what was left of it stays bold.
    const kept: Line['bold'] = [];
    if (s < from) kept.push([s, from]);
    if (e > to) kept.push([to + delta, e + delta]);
    return kept;
  });
  return { text, bold: bold.filter(([s, e]) => e > s) };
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
