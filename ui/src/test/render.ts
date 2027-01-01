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
    // Home is titled with a date. With nothing saved it is this device's, whatever the month.
    name: /December|Talaria|day \d{1,2} [A-Z][a-z]+/,
  });
  await screen.findByRole('button', { name: 'Search and commands' });
  await new Promise((r) => setTimeout(r, 0));
  return { engine, user, view };
}

export const places = () => screen.getByRole('navigation', { name: 'Places' });
export const dialog = (name?: string | RegExp) => screen.getByRole('dialog', { name });
export const waitingList = () => within(screen.getByRole('region', { name: 'Waiting for you' }));
/** The changes asked for, leaving out that a mail has been seen. */
export const changes = (engine: ReturnType<typeof fakeEngine>) =>
  engine.calls.filter(
    (c) => c.method === 'module_act' && (c.params as { name: string }).name !== 'opened',
  );
/** Longer than the double-press guard. */
export const settle = () => new Promise((r) => setTimeout(r, 450));
/** The button that opens a mail's row, which others may name too. */
export const mailRow = (name: RegExp) =>
  screen.getAllByRole('button', { name }).find((button) => button.hasAttribute('data-item'))!;
/**
 * Every screen, with Mail's items in the dialog: what the shell's dialog is tried with, Mail's
 * three short mails being the handiest items. The app itself shows a mail on Mail's screen.
 */
export const mailInDialog = registry.map((m) =>
  m.id === 'mail' ? { ...m, show: undefined, fills: undefined } : m,
);
