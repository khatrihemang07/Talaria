/**
 * A plain mail in the parts it is shown in: what was said, and what was quoted from earlier
 * mail, which is folded. Nothing is taken out: each part is the mail's own characters.
 */
export type Part = { text: string; quoted: boolean };

const marked = (line: string) => line.startsWith('>');
/** "On Friday Daniel wrote:", which a mail client may wrap onto two lines. */
function attributes(lines: string[], at: number): number {
  const first = lines[at]!.trim();
  if (!/^On\b/.test(first)) return 0;
  if (/\bwrote:$/.test(first)) return 1;
  return /\bwrote:$/.test(lines[at + 1]?.trim() ?? '') ? 2 : 0;
}

export function quotedParts(text: string): Part[] {
  const lines = text.split('\n');
  const quoted = lines.map(() => false);
  for (let at = 0; at < lines.length; at++) {
    const head = attributes(lines, at);
    if (head) {
      const rest = lines.slice(at + head);
      // Without marks the whole of the earlier mail follows.
      const end = rest.some(marked) ? at + head : lines.length;
      quoted.fill(true, at, end);
      at = end - 1;
    } else if (marked(lines[at]!)) quoted[at] = true;
  }
  // A blank line between quoted ones belongs to them.
  for (let at = 1; at < lines.length; at++) {
    if (quoted[at] || lines[at]!.trim() || !quoted[at - 1]) continue;
    const next = lines.findIndex((line, i) => i > at && line.trim());
    if (next > 0 && quoted[next]) quoted[at] = true;
  }
  const parts: Part[] = [];
  lines.forEach((line, i) => {
    const last = parts.at(-1);
    if (last && last.quoted === quoted[i]) last.text += `\n${line}`;
    else parts.push({ text: line, quoted: quoted[i]! });
  });
  // A mail that is nothing but a quotation is shown as it is.
  return parts.some((p) => !p.quoted && p.text.trim()) ? parts : [{ text, quoted: false }];
}
