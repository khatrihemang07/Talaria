/** Bold words through typing: what a selection takes with it. */
import { describe, expect, it } from 'vitest';
import { marked, parse, retype } from './bold';

const typed = (from: string, start: number, end: number, put: string) => {
  const line = parse(from);
  const text = line.text.slice(0, start) + put + line.text.slice(end);
  return marked(retype(line, text, [start, end]));
};

describe('typing over a selection', () => {
  const line = 'Cut **search** time';

  it('keeps the bold of words changed inside it', () => {
    expect(typed(line, 4, 10, 'lookup')).toBe('Cut **lookup** time');
    expect(typed(line, 6, 8, 'xx')).toBe('Cut **sexxch** time');
  });

  it('takes the plain weight when it covers more than the bold', () => {
    expect(typed(line, 0, 15, 'Faster')).toBe('Faster');
    expect(typed(line, 0, 10, 'Trimmed')).toBe('Trimmed time');
  });

  it('keeps what is bold outside what was selected', () => {
    expect(typed(line, 7, 15, 'd')).toBe('Cut **sea**d');
  });
});
