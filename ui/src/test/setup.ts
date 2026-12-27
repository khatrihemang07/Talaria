import { afterEach } from 'vitest';

// jsdom has no layout: give the few layout calls the interface makes harmless answers.
Element.prototype.scrollIntoView ??= () => {};
// jsdom has no real pointers to capture.
Element.prototype.setPointerCapture = () => {};
globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
};
// jsdom has no animations: finish them at once.
Element.prototype.animate ??= () => {
  const animation = { onfinish: null as (() => void) | null, cancel() {}, currentTime: 0 };
  queueMicrotask(() => animation.onfinish?.());
  return animation as unknown as Animation;
};
// jsdom does not write `inert` to the element, as browsers do.
if (!('inert' in HTMLElement.prototype)) {
  Object.defineProperty(HTMLElement.prototype, 'inert', {
    get(this: HTMLElement) {
      return this.hasAttribute('inert');
    },
    set(this: HTMLElement, on: boolean) {
      this.toggleAttribute('inert', on);
    },
  });
}
// What one test leaves behind is not the next one's.
afterEach(() => localStorage.clear());
