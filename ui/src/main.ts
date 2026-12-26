import '@fontsource-variable/figtree';
import './lib/design/index.css';
import { mount } from 'svelte';
import { createClient } from './lib/client/client';
import { defaultTransport } from './lib/client/transport';
import { registry } from './modules';
import App from './shell/App.svelte';
import { paintRememberedTheme } from './shell/theme';

paintRememberedTheme();

const transport = defaultTransport();

mount(App, {
  target: document.getElementById('root')!,
  props: { client: createClient(transport), registry, host: transport.host ?? false },
});
