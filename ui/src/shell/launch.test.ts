import { render, screen, waitFor } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';
import { createClient } from '../lib/client/client';
import { registry } from '../modules';
import { fakeEngine } from '../test/fake-engine';
import App from './App.svelte';

const launch = () => {
  window.innerWidth = 390;
  const engine = fakeEngine();
  const shown = vi.fn();
  const release = engine.hold('modules_list');
  render(App, { client: createClient({ ...engine.transport, shown }), registry });
  return { shown, release };
};
const tabs = () => screen.queryByRole('navigation', { name: 'Places' });

describe('launch', () => {
  it('draws and announces nothing until the module list is in', async () => {
    const { shown, release } = launch();
    await new Promise((r) => setTimeout(r, 100));
    expect(shown).not.toHaveBeenCalled();
    expect(tabs()).toBeNull();

    release();
    await waitFor(() => expect(shown).toHaveBeenCalled());
    expect(screen.getByRole('button', { name: 'Mail' })).toBeTruthy();
  });

  it('gives up waiting after a second', async () => {
    const { shown } = launch();
    await waitFor(() => expect(shown).toHaveBeenCalled(), { timeout: 2000 });
    expect(tabs()).not.toBeNull();
  });
});
