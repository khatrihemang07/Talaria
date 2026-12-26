// Android only: system bar icons follow the app theme, and safe-area insets reach CSS.
(() => {
  const host = () => window.TalariaAndroid;
  window.addEventListener('talaria:theme', (e) => host()?.setTheme(e.detail.theme));
  window.__talariaInsets = () => {
    const root = document.documentElement;
    if (!host() || !root) return;
    const { top, bottom } = JSON.parse(host().insets());
    root.style.setProperty('--host-safe-top', `${top}px`);
    root.style.setProperty('--host-safe-bottom', `${bottom}px`);
  };
  window.addEventListener('DOMContentLoaded', window.__talariaInsets);
})();
