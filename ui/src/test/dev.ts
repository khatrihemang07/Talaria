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
  modules: ['money'],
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
// ?zoom=2 stands for Android's largest system text, which multiplies every font size.
const zoom = Number(asked.get('zoom'));
if (zoom) {
  const style = document.createElement('style');
  const size = asked.get('size') === 'extra_large' ? 1.2 : 1;
  style.textContent = `:root, :root[data-text], body.is-phone { --ts: ${zoom * size} !important }
    body > div[style*="font-size:100px"], body > div[style*="font-size: 100px"] { font-size: ${100 * zoom}px !important }`;
  document.head.append(style);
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
