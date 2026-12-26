import '@fontsource-variable/figtree';
import './lib/design/index.css';
import { mount } from 'svelte';
import { createClient } from './lib/client/client';
import { defaultTransport } from './lib/client/default';
import { real } from './modules/real';
import App from './shell/App.svelte';
import { paintRememberedTheme } from './shell/theme';

paintRememberedTheme();

async function start() {
  // The samples' screens are not even built into production.
  const registry = __SANDBOX__ ? (await import('./modules')).registry : real;
  const transport = defaultTransport();
  mount(App, {
    target: document.getElementById('root')!,
    props: { client: createClient(transport), registry, host: transport.host ?? false },
  });
}

void start();
