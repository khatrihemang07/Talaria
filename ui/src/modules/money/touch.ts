/** A finger has no hover, so what opens is a button: told by the pointer, never by the width. */
export const byFinger = (platform: string) =>
  platform === 'android' || !!window.matchMedia?.('(pointer: coarse)').matches;
