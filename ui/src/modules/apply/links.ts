/**
 * The links in any text, each once, as the form counts them. The engine does its own finding.
 */
export const links = (text: string): string[] => [
  ...new Set(
    (text.match(/https?:\/\/[^\s<>"']+/g) ?? []).map((link) => link.replace(/[.,;:!?)\]}]+$/, '')),
  ),
];

/**
 * Put a pasted link on a line of its own, so that several pasted one after another on a phone do
 * not run together.
 */
export function pasted(value: string, start: number, end: number, text: string) {
  const before = value.slice(0, start);
  const after = value.slice(end);
  const lead = before && !/\s$/.test(before) ? '\n' : '';
  const tail = /\s$/.test(text) || /^\s/.test(after) ? '' : '\n';
  const piece = `${lead}${text}${tail}`;
  return { value: `${before}${piece}${after}`, caret: before.length + piece.length };
}
