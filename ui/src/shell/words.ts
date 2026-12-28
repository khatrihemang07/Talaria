export const counted = (count: number, one: string, many = `${one}s`) =>
  `${count} ${count === 1 ? one : many}`;

const DOLLARS = new Intl.NumberFormat('en-US', { style: 'currency', currency: 'USD' });
/** What AI cost. A little is said to be little, never nothing. */
export const dollars = (usd: number) =>
  usd > 0 && usd < 0.01 ? 'under $0.01' : DOLLARS.format(usd);

export const capital = (words: string) => words.charAt(0).toUpperCase() + words.slice(1);
