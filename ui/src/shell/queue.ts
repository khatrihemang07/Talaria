/** The items the modal is working through. */
export type Queue = { list: string; keys: string[]; at: number };

/**
 * An item is finished with: the next takes its place. The waiting list wraps round to what was
 * skipped; any other list closes after its last item (null).
 */
export function complete(queue: Queue, key: string): Queue | null {
  const index = queue.keys.indexOf(key);
  if (index < 0) return queue;
  const keys = queue.keys.filter((k) => k !== key);
  let at = index < queue.at ? queue.at - 1 : queue.at;
  if (at >= keys.length && queue.list === 'wait') at = 0;
  return at >= keys.length ? null : { list: queue.list, keys, at };
}

/** Undo puts an item back where it was and shows it. */
export function restore(queue: Queue, key: string, index: number): Queue {
  const keys = queue.keys.filter((k) => k !== key);
  keys.splice(index, 0, key);
  return { list: queue.list, keys, at: index };
}

export function step(queue: Queue, by: number): Queue {
  const at = queue.at + by;
  return at < 0 || at >= queue.keys.length ? queue : { ...queue, at };
}
