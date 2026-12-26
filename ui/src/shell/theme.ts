/** The theme last shown, painted again before the engine has answered so a reload does not flash. */
const KEY = 'talaria.theme';

export function rememberTheme(theme: 'light' | 'dark') {
  try {
    localStorage.setItem(KEY, theme);
  } catch {
    // Without storage the first paint follows the device.
  }
}

export function paintRememberedTheme() {
  let theme: string | null = null;
  try {
    theme = localStorage.getItem(KEY);
  } catch {
    // As above.
  }
  const dark = window.matchMedia?.('(prefers-color-scheme: dark)').matches;
  document.documentElement.setAttribute('data-theme', theme ?? (dark ? 'dark' : 'light'));
}
