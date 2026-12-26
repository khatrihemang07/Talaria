/** Scrollbar thumbs show only while something is being scrolled. */
export function scrollingBars(root: Document): () => void {
  const timers = new WeakMap<Element, ReturnType<typeof setTimeout>>();
  const onScroll = (event: Event) => {
    const el = event.target;
    if (!(el instanceof Element)) return;
    el.classList.add('scrolling');
    clearTimeout(timers.get(el));
    timers.set(
      el,
      setTimeout(() => el.classList.remove('scrolling'), 900),
    );
  };
  root.addEventListener('scroll', onScroll, true);
  return () => root.removeEventListener('scroll', onScroll, true);
}
