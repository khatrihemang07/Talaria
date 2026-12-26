// jsdom has no layout: give the few layout calls the interface makes harmless answers.
Element.prototype.scrollIntoView ??= () => {};
Element.prototype.setPointerCapture ??= () => {};
