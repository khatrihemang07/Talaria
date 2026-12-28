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

/**
 * How far the label over the chosen column is moved so that the chart's edge cuts nothing off it.
 * One whose column is out of view goes out with it.
 */
export function labelShift(at: {
  /** The middle of its column, along the whole chart. */
  centre: number;
  width: number;
  /** The first and last points in view. */
  from: number;
  to: number;
}): number {
  const { centre, width, from, to } = at;
  if (centre < from || centre > to) return 0;
  const left = centre - width / 2;
  return Math.max(from, Math.min(left, to - width)) - left;
}
