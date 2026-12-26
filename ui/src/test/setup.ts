// jsdom has no layout: give the few layout calls the interface makes harmless answers.
Element.prototype.scrollIntoView ??= () => {};
// jsdom has no real pointers to capture.
Element.prototype.setPointerCapture = () => {};
globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
};
