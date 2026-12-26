/**
 * An amount as typed: 1000, 1,000, 1,000.50, 1000.5, or 12,50 with exactly two digits after a
 * decimal comma. Anything else is null, so it is never read as a different amount.
 */
export function parseAmount(text: string): number | null {
  const typed = text.trim();
  if (/^(\d+|\d{1,3}(,\d{3})+)(\.\d{1,2})?$/.test(typed)) return Number(typed.replaceAll(',', ''));
  if (/^\d+,\d{2}$/.test(typed)) return Number(typed.replace(',', '.'));
  return null;
}
