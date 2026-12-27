/**
 * For a form with buttons of its own inside a sheet: while it is typed in, all of it is kept in
 * sight, above the keyboard. Put it on a form with the class `r-inline`.
 */
export function inSight(form: HTMLElement) {
  const show = () => {
    const scroller = form.closest('.mbody');
    if (!scroller || !form.contains(document.activeElement)) return;
    // Too tall to fit: its end matters, where the buttons are.
    form.scrollIntoView({
      block: form.offsetHeight > scroller.clientHeight ? 'end' : 'nearest',
    });
  };
  // After the footer has gone and the keyboard has come.
  const soon = () => setTimeout(show);
  form.addEventListener('focusin', soon);
  const resized = new ResizeObserver(show);
  const scroller = form.closest('.mbody');
  if (scroller) resized.observe(scroller);
  // Grown by what is typed or shown in it, its buttons would slide under the keyboard.
  resized.observe(form);
  return () => {
    form.removeEventListener('focusin', soon);
    resized.disconnect();
  };
}
