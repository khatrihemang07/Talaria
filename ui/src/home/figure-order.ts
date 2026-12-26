/** `ids` in the user's order; ids they have not placed follow in the order given. */
export function ordered(ids: string[], order: string[]): string[] {
  const placed = order.filter((id) => ids.includes(id));
  return [...new Set([...placed, ...ids])];
}

/** The order to save after moving `id` to position `to`, or null if nothing moves. */
export function moved(ids: string[], order: string[], id: string, to: number): string[] | null {
  const list = ordered(ids, order);
  const from = list.indexOf(id);
  if (from < 0 || to < 0 || to >= list.length || to === from) return null;
  list.splice(from, 1);
  list.splice(to, 0, id);
  // Keep the places of modules that are off for now.
  return [...list, ...order.filter((x) => !list.includes(x))];
}
