/** How far back to fetch from a sender. */
import type { MoneyBack } from './types';

/** A year first: what most people want of a sender just turned on. */
export const BACK: { value: MoneyBack; label: string }[] = [
  { value: 'twelve', label: '12 months' },
  { value: 'new', label: 'Only new ones' },
  { value: 'three', label: '3 months' },
  { value: 'six', label: '6 months' },
  { value: 'all', label: 'Everything' },
];

export const backSaid = (back: MoneyBack) => BACK.find((b) => b.value === back)!.label;
