/**
 * Escape in a date field puts it back as it was, and stays. Only a second Escape, with nothing
 * touched between, does what it does elsewhere.
 */
export const putBack = (restore: (field: HTMLInputElement) => void) => (node: HTMLInputElement) => {
  let done = false;
  const key = (e: KeyboardEvent) => {
    if (e.key !== 'Escape') {
      done = false;
      return;
    }
    if (done) return;
    done = true;
    e.preventDefault();
    e.stopPropagation();
    restore(node);
  };
  const again = () => {
    done = false;
  };
  node.addEventListener('keydown', key);
  node.addEventListener('input', again);
  node.addEventListener('blur', again);
  return () => {
    node.removeEventListener('keydown', key);
    node.removeEventListener('input', again);
    node.removeEventListener('blur', again);
  };
};

/** Set twice, so that parts typed into an unfinished date are cleared too. */
export function setDay(field: HTMLInputElement, day: string) {
  field.value = '';
  field.value = day;
}
