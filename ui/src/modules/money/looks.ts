/** The one place a category's colour and icon names become tokens and icons. */
import type { IconName } from '../../lib/design/icons';
import type { MoneyCategory, MoneyColour, MoneyFace, MoneyIcon } from './types';

export const COLOURS: [MoneyColour, string][] = [
  ['blue', 'Blue'],
  ['orange', 'Orange'],
  ['violet', 'Violet'],
  ['green', 'Green'],
  ['pink', 'Pink'],
  ['gold', 'Gold'],
  ['teal', 'Teal'],
  ['red', 'Red'],
  ['indigo', 'Indigo'],
  ['grey', 'Grey'],
];

export const ICON_NAMES: Record<MoneyIcon, { icon: IconName; label: string }> = {
  house: { icon: 'house', label: 'House' },
  heart: { icon: 'heart', label: 'Heart' },
  people: { icon: 'people', label: 'People' },
  basket: { icon: 'basket', label: 'Basket' },
  bag: { icon: 'bag', label: 'Bag' },
  fork: { icon: 'utensils', label: 'Food' },
  train: { icon: 'train', label: 'Train' },
  bank: { icon: 'bank', label: 'Bank' },
  rising: { icon: 'rising', label: 'Rising' },
  dots: { icon: 'dots', label: 'Dots' },
  question: { icon: 'question', label: 'Question' },
  pill: { icon: 'pill', label: 'Medicine' },
  book: { icon: 'book', label: 'Book' },
  ticket: { icon: 'ticket', label: 'Ticket' },
  gift: { icon: 'gift', label: 'Gift' },
  phone: { icon: 'phone', label: 'Phone' },
  paw: { icon: 'paw', label: 'Paw' },
  tools: { icon: 'tools', label: 'Tools' },
};

export const colourOf = (colour: MoneyColour | undefined) => `var(--cat-${colour ?? 'grey'})`;

export const find = (categories: MoneyCategory[], id: string | null | undefined) =>
  id ? categories.find((c) => c.id === id) : undefined;

export function lookOf(categories: MoneyCategory[], id: string | null | undefined) {
  const c = find(categories, id);
  return {
    name: c?.name ?? 'Not sorted',
    colour: colourOf(c?.colour),
    icon: ICON_NAMES[c?.icon ?? 'question'].icon,
  };
}

/** A steady hue for a person's initials. */
export function hueOf(face: MoneyFace): number {
  let n = 0;
  for (const letter of face.id ?? face.name) n = (n * 31 + letter.charCodeAt(0)) % 997;
  return [12, 38, 96, 150, 186, 215, 258, 292, 330][n % 9]!;
}

export function initials(name: string): string {
  const words = name.split(/\s+/).filter(Boolean);
  const last = words.length > 1 ? words[words.length - 1]!.charAt(0) : '';
  return ((words[0]?.charAt(0) ?? '') + last).toUpperCase();
}
