const LARGEST = 1_000_000;

/**
 * An amount as typed: 1000, 1,000, 1,000.50, 1000.5, or 12,50 with exactly two digits after a
 * decimal comma, up to 1,000,000.00. Anything else is null, so it is never read as a different
 * amount.
 */
export function parseAmount(text: string): number | null {
  const typed = text.trim();
  let value: number;
  if (/^(\d+|\d{1,3}(,\d{3})+)(\.\d{1,2})?$/.test(typed)) value = Number(typed.replaceAll(',', ''));
  else if (/^\d+,\d{2}$/.test(typed)) value = Number(typed.replace(',', '.'));
  else return null;
  return value <= LARGEST ? value : null;
}
