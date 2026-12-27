/** A finger drawn through points, `ms` apart. jsdom has no layout, so sheets are given a size. */
export function drag(on: Element, points: [number, number][], ms = 16) {
  let time = 1000;
  const send = (type: string, at: [number, number]) => {
    const event = new Event(type, { bubbles: true, cancelable: true });
    const changed = [{ clientX: at[0], clientY: at[1] }];
    Object.defineProperties(event, {
      // A lifted finger is no longer on the glass, only among those that changed.
      touches: { value: type === 'touchend' ? [] : changed },
      changedTouches: { value: changed },
      timeStamp: { value: time },
    });
    on.dispatchEvent(event);
    time += ms;
  };
  send('touchstart', points[0]!);
  for (const point of points.slice(1)) send('touchmove', point);
  time -= ms;
  send('touchend', points.at(-1)!);
}

export function sized(height = 700, width = 390) {
  const size = { offsetHeight: height, offsetWidth: width };
  const before = Object.keys(size).map(
    (key) => [key, Object.getOwnPropertyDescriptor(HTMLElement.prototype, key)!] as const,
  );
  for (const [key, value] of Object.entries(size))
    Object.defineProperty(HTMLElement.prototype, key, { configurable: true, get: () => value });
  return () => {
    for (const [key, was] of before) Object.defineProperty(HTMLElement.prototype, key, was);
  };
}
