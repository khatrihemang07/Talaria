// Android only: system bar icons follow the app theme, and safe-area insets reach CSS.
(() => {
  const host = () => window.TalariaAndroid;
  window.addEventListener('talaria:theme', (e) => host()?.setTheme(e.detail.theme));
  window.__talariaInsets = () => {
    const root = document.documentElement;
    if (!host() || !root) return;
    const insets = JSON.parse(host().insets());
    for (const [side, size] of Object.entries(insets)) {
      root.style.setProperty(`--host-safe-${side}`, `${size}px`);
    }
  };
  window.addEventListener('DOMContentLoaded', window.__talariaInsets);
})();
