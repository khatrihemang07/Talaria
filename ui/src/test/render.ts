import { render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { createClient } from '../lib/client/client';
import { registry } from '../modules';
import App from '../shell/App.svelte';
import { type FakeOptions, fakeEngine } from './fake-engine';

export async function renderApp(
  options: FakeOptions = {},
  width = 1440,
  /** Pass an engine from an earlier render to start again with what it remembers. */
  engine = fakeEngine(options),
  screens = registry,
) {
  window.innerWidth = width;
  const user = userEvent.setup();
  const view = render(App, { client: createClient(engine.transport), registry: screens });
  await screen.findByRole('heading', {
    level: 1,
    name: /December|Talaria/,
  });
  await screen.findByRole('button', { name: 'Search and commands' });
  await new Promise((r) => setTimeout(r, 0));
  return { engine, user, view };
}

export const places = () => screen.getByRole('navigation', { name: 'Places' });
export const dialog = (name?: string | RegExp) => screen.getByRole('dialog', { name });
export const waitingList = () => within(screen.getByRole('region', { name: 'Waiting for you' }));
/** Longer than the double-press guard. */
export const settle = () => new Promise((r) => setTimeout(r, 450));
