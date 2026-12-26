/** Arrow keys inside a radio group: select the neighbour and move focus to it. */
export function arrowStep(
  event: KeyboardEvent,
  index: number,
  count: number,
  select: (next: number) => void,
) {
  const forward = event.key === 'ArrowRight' || event.key === 'ArrowDown';
  const back = event.key === 'ArrowLeft' || event.key === 'ArrowUp';
  if (!forward && !back) return;
  event.preventDefault();
  event.stopPropagation();
  const next = (index + (forward ? 1 : count - 1)) % count;
  const group = (event.currentTarget as HTMLElement).parentElement;
  select(next);
  group?.querySelectorAll<HTMLElement>('[role="radio"]')[next]?.focus();
}
