/**
 * The interface on the fake engine, served at /dev.html by `vite` alone. The address says how it
 * stands, such as ?theme=dark&size=extra_large&phone&empty.
 */
import '@fontsource-variable/figtree';
import '../lib/design/index.css';
import { mount } from 'svelte';
import { createClient } from '../lib/client/client';
import { registry } from '../modules';
import App from '../shell/App.svelte';
import { fakeEngine } from './fake-engine';

const asked = new URLSearchParams(location.search);
const phone = asked.has('phone');

const engine = fakeEngine({
  // ?all adds the other modules, for how their figures sit beside this one's.
  modules: asked.has('all')
    ? ['mail', 'apply', 'money', 'resume']
    : asked.has('mail')
      ? ['mail', 'money']
      : ['money'],
  // ?mail=off|looking|none|some|many|trouble|fetching|noaccount: how statements from Mail stand.
  // ?mail=some&arrived adds a sender found by itself since.
  ...(asked.get('mail') === 'noaccount'
    ? { noMail: 'Connect a Google account in Mail first.' }
    : {}),
  // ?history puts changes under Home's Activity.
  activity: asked.has('history')
    ? [
        {
          title: 'Statement counted',
          detail: 'Harbour Card, 1 to 18 December 2026',
          at: '2026-12-19T09:00',
          module: 'money',
        },
        {
          title: 'Payee sorted',
          detail: 'Maple Residency, Home and bills',
          module: 'money',
          item: { module: 'money', id: 'payee:rent' },
        },
      ]
    : [],
  settings: {
    theme: (asked.get('theme') as 'light' | 'dark') ?? 'light',
    textSize: (asked.get('size') as 'standard' | 'extra_large') ?? 'standard',
  },
  device: phone
    ? { platform: 'android', name: 'Phone', role: 'companion', engineName: 'Sam’s MacBook' }
    : {},
  money: {
    empty: asked.has('empty'),
    placed: asked.has('placed'),
    ...(asked.has('nostops') ? { stops: [] } : {}),
    ...(asked.has('mail') && !['off', 'noaccount'].includes(asked.get('mail')!)
      ? {
          mail: {
            allowed: true,
            arrived: asked.has('arrived'),
            ...(asked.get('mail') === 'looking' ? { busy: 'finding' as const } : {}),
            ...(asked.get('mail') === 'none' ? { found: 'none' as const } : {}),
            ...(['some', 'trouble', 'fetching'].includes(asked.get('mail')!)
              ? { found: 'some' as const }
              : {}),
            ...(asked.get('mail') === 'many' ? { found: 'many' as const } : {}),
            ...(asked.get('mail') === 'trouble' ? { trouble: 'Sign in to Google again.' } : {}),
            ...(asked.get('mail') === 'fetching' ? { busy: 'fetching' as const } : {}),
          },
        }
      : {}),
    ...(asked.has('reading') ? { reading: { now: 'Harbour-Card-Dec.pdf', waiting: 2 } } : {}),
    ...(asked.has('held') ? { held: Number(asked.get('held')) } : {}),
    ...(asked.has('failed')
      ? {
          failed: Array.from({ length: Number(asked.get('failed')) }, (_, i) => ({
            id: `f${i}`,
            file: `Scan-${i + 1}.pdf`,
            reason: 'This is not a statement.',
          })),
        }
      : {}),
  },
});
Object.assign(window, { engine });
// ?zoom=2 stands for Android's largest system text as a phone showed it: the words are drawn
// larger, while widths, paddings and what CSS reckons in em stay as they were.
const zoom = Number(asked.get('zoom'));
if (zoom) {
  // What the shell measures the zoom by.
  const probe = document.createElement('style');
  probe.textContent = `body > div[style*="font-size:100px"], body > div[style*="font-size: 100px"] { font-size: ${100 * zoom}px !important }`;
  document.head.append(probe);
  const holdsWords = (el: Element) =>
    el.matches('input, textarea, select') ||
    [...el.childNodes].some((n) => n.nodeType === 3 && n.textContent?.trim());
  let waiting = 0;
  const watch = new MutationObserver(() => {
    cancelAnimationFrame(waiting);
    waiting = requestAnimationFrame(enlarge);
  });
  function enlarge() {
    watch.disconnect();
    for (const el of document.querySelectorAll<HTMLElement>('[data-zoomed]')) {
      el.style.removeProperty('font-size');
      el.removeAttribute('data-zoomed');
    }
    const found = new Map<HTMLElement, number>();
    for (const el of document.querySelectorAll<HTMLElement>('body *')) {
      // A figure that fits itself takes its size from the one around it.
      const at = el.hasAttribute('data-fit') ? el.parentElement! : el;
      if (holdsWords(el)) found.set(at, Number.parseFloat(getComputedStyle(at).fontSize));
    }
    for (const [el, size] of found) {
      el.style.setProperty('font-size', `${size * zoom}px`, 'important');
      el.dataset.zoomed = '';
    }
    watch.observe(document.body, { childList: true, subtree: true, characterData: true });
  }
  requestAnimationFrame(enlarge);
}

// ?slow answers as late as an engine at work might.
if (asked.has('slow')) {
  const send = engine.transport.send.bind(engine.transport);
  engine.transport.send = async (method, params) => {
    await new Promise((r) => setTimeout(r, Number(asked.get('slow')) || 250));
    return send(method, params);
  };
}
// A password tried is answered a moment later, as by the reader.
setInterval(() => {
  if (!asked.has('reading')) engine.money.finishReading();
}, 1500);

mount(App, {
  target: document.getElementById('root')!,
  props: { client: createClient(engine.transport), registry, host: false },
});
