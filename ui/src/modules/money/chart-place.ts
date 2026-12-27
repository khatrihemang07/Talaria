/**
 * How far along a chart that slides is scrolled. Opened on other months, it starts on whole
 * columns with the month shown second from the right; otherwise it keeps its place, moving only
 * as far as brings that month into view.
 */
export function chartPlace(at: {
  /** Whole columns in view. */
  fit: number;
  wide: number;
  scrolled: number;
  /** Which of the twelve is shown. */
  month: number;
  fresh: boolean;
}): number {
  const { fit, wide, scrolled, month, fresh } = at;
  if (fresh) return Math.max(0, Math.min(12 - fit, month + 2 - fit)) * wide;
  if (month * wide < scrolled) return month * wide;
  if ((month + 1) * wide > scrolled + fit * wide) return (month + 1 - fit) * wide;
  return scrolled;
}
