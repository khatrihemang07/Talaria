/** Pressing a settings row presses its switch, which stays the one control for keys and readers. */
export function pressSwitch(event: MouseEvent & { currentTarget: HTMLElement }) {
  if ((event.target as Element).closest('button, input, select, textarea, a')) return;
  event.currentTarget.querySelector<HTMLElement>(':scope > [role="switch"]')?.click();
}
