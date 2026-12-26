import '@fontsource-variable/figtree';
import './lib/design/index.css';
import { mount } from 'svelte';
import { createClient } from './lib/client/client';
import { defaultTransport } from './lib/client/transport';
import App from './shell/App.svelte';
import { paintRememberedTheme } from './shell/theme';

paintRememberedTheme();

async function start() {
  // Production has no module screens: the sample ones are not even built into it.
  const registry = __SANDBOX__ ? (await import('./modules')).registry : [];
  const transport = defaultTransport();
  mount(App, {
    target: document.getElementById('root')!,
    props: { client: createClient(transport), registry, host: transport.host ?? false },
  });
}

void start();
