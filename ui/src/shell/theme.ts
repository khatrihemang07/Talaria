import { type TextSize, textSizeOf } from './fit';

/**
 * The theme and text size last shown, painted again before the engine has answered so a reload does
 * not flash.
 */
const KEY = 'talaria.theme';
const SIZE_KEY = 'talaria.textSize';

export function rememberTheme(theme: 'light' | 'dark') {
  try {
    localStorage.setItem(KEY, theme);
  } catch {
    // Without storage the first paint follows the device.
  }
}

export function rememberTextSize(size: TextSize) {
  try {
    localStorage.setItem(SIZE_KEY, size);
  } catch {
    // Without storage the first paint is at Standard.
  }
}

export function paintRememberedTheme() {
  let theme: string | null = null;
  let size: string | null = null;
  try {
    theme = localStorage.getItem(KEY);
    size = localStorage.getItem(SIZE_KEY);
  } catch {
    // As above.
  }
  document.documentElement.setAttribute('data-text', textSizeOf(size));
  const dark = window.matchMedia?.('(prefers-color-scheme: dark)').matches;
  document.documentElement.setAttribute('data-theme', theme ?? (dark ? 'dark' : 'light'));
}
