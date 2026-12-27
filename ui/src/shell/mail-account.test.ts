import { screen, waitFor, within } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import { dialog, renderApp } from '../test/render';

describe('connecting a Google account', () => {
  it('says in Talaria why the last try did not work', async () => {
    const reason = 'Signing in took too long.';
    const { user } = await renderApp({
      mail: { mailbox: { address: null, status: { state: 'disconnected', reason } } },
    });
    await user.click(screen.getByRole('button', { name: 'Settings' }));
    await user.click(within(dialog('Settings')).getByRole('button', { name: 'Mail' }));
    await user.click(within(dialog('Settings')).getByRole('button', { name: /^Google account/ }));
    await waitFor(() =>
      expect(within(dialog('Settings')).getByRole('alert').textContent).toContain(reason),
    );
  });
});
