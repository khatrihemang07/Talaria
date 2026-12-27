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
  },
});
Object.assign(window, { engine });

mount(App, {
  target: document.getElementById('root')!,
  props: { client: createClient(engine.transport), registry, host: false },
});
