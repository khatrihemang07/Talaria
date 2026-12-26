/** Settings, Devices: pairing, removing and browser access. */
import { screen, waitFor, within } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { PairedDevice } from '../lib/client/bindings';
import { type FakeOptions, MAC, PHONE } from '../test/fake-engine';
import { dialog, renderApp, settle } from '../test/render';

const tablet: PairedDevice = {
  id: 'd2',
  name: 'Sam’s iPad',
  kind: 'browser',
  connected: false,
  lastSeen: '2026-12-25T12:35:00Z',
  current: false,
};
const phone: PairedDevice = {
  id: 'd1',
  name: 'Sam’s phone',
  kind: 'android',
  connected: true,
  lastSeen: null,
  current: false,
};

async function devices(options: FakeOptions = {}) {
  const app = await renderApp(options);
  await app.user.click(screen.getByRole('button', { name: 'Settings' }));
  await app.user.click(within(dialog('Settings')).getByRole('button', { name: 'Devices' }));
  const pane = within(dialog('Settings'));
  await pane.findByRole('switch', { name: 'Browser access' });
  return { ...app, pane };
}
const sent = (app: Awaited<ReturnType<typeof devices>>, method: string) =>
  app.engine.calls.filter((c) => c.method === method).map((c) => c.params);
const adding = () => within(dialog('Add a device'));
const add = async (app: Awaited<ReturnType<typeof devices>>) => {
  await app.user.click(app.pane.getByRole('button', { name: 'Add a device' }));
  await waitFor(() => expect(dialog('Add a device')).toBeTruthy());
};

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllEnvs();
});

describe('the devices list', () => {
  it('shows the Mac and each paired device with when it was seen', async () => {
    vi.stubEnv('TZ', 'Asia/Kolkata');
    vi.useFakeTimers({ toFake: ['Date'] });
    vi.setSystemTime('2026-12-26T04:50:00Z');
    const app = await devices({ paired: [phone, tablet] });
    const text = dialog('Settings').textContent?.replace(/\s+/g, ' ');
    expect(text).toContain('This Mac');
    expect(text).toContain('The engine. This device.');
    expect(text).toContain('Android phone. Connected now');
    expect(text).toContain('Browser. Last seen yesterday at 18:05');
    expect(app.pane.getByRole('button', { name: 'Remove Sam’s iPad' })).toBeTruthy();
  });

  it.each([
    ['2026-12-25T20:00:00Z', 'today at 01:30'],
    ['2026-12-25T12:35:00Z', 'yesterday at 18:05'],
    ['2026-12-22T09:00:00Z', 'Tue 22 Dec'],
  ])('shows %s, which is UTC, in this device’s own time', async (lastSeen, words) => {
    vi.stubEnv('TZ', 'Asia/Kolkata');
    vi.useFakeTimers({ toFake: ['Date'] });
    vi.setSystemTime('2026-12-26T04:50:00Z');
    await devices({ paired: [{ ...tablet, lastSeen }] });
    expect(dialog('Settings').textContent).toContain(`Browser. Last seen ${words}`);
  });

  it('asks before removing, in other words for this device', async () => {
    const app = await devices({
      device: PHONE,
      paired: [
        { ...phone, current: true },
        { ...phone, id: 'd3', name: 'Sam’s other phone' },
      ],
    });
    await app.user.click(app.pane.getByRole('button', { name: 'Remove Sam’s other phone' }));
    expect(dialog('Remove Sam’s other phone?').textContent).toContain(
      'It loses access at once. Its saved copy is erased the next time it tries to connect.',
    );
    await app.user.click(
      within(dialog('Remove Sam’s other phone?')).getByRole('button', { name: 'Cancel' }),
    );
    expect(sent(app, 'device_remove')).toEqual([]);

    await app.user.click(app.pane.getByRole('button', { name: 'Remove Sam’s phone' }));
    expect(dialog('Remove Sam’s phone?').textContent).toContain(
      'This device loses access at once and its saved copy is erased. You can pair it again later.',
    );
    await app.user.click(
      within(dialog('Remove Sam’s phone?')).getByRole('button', { name: 'Remove' }),
    );
    expect(sent(app, 'device_remove')).toEqual([{ id: 'd1' }]);
    expect(dialog('Settings').textContent).toContain(MAC);
  });

  it('promises no erasing for a browser, which keeps no saved copy', async () => {
    const app = await devices({ paired: [tablet] });
    await app.user.click(app.pane.getByRole('button', { name: 'Remove Sam’s iPad' }));
    const text = dialog('Remove Sam’s iPad?').textContent;
    expect(text).toContain('It loses access at once.');
    expect(text).not.toContain('saved copy');
  });

  it('gives the reason browser access is not working, in its row', async () => {
    await devices({ browser: { enabled: true, state: 'not_installed' } });
    expect(dialog('Settings').textContent).toContain('Tailscale is not installed on this Mac.');
  });

  it('turns browser access on and off', async () => {
    const app = await devices();
    const toggle = app.pane.getByRole('switch', { name: 'Browser access' });
    expect(toggle.getAttribute('aria-checked')).toBe('false');
    await app.user.click(toggle);
    await waitFor(() => expect(toggle.getAttribute('aria-checked')).toBe('true'));
    expect(dialog('Settings').textContent).toContain('https://sams-macbook.example.ts.net');
    expect(sent(app, 'browser_access_set')).toEqual([{ enabled: true }]);
  });
});

describe('adding a device', () => {
  it('shows a code to scan or type, then closes itself once the device is paired', async () => {
    const app = await devices();
    await add(app);
    await waitFor(() =>
      expect(adding().getByRole('img', { name: 'Pairing code to scan' })).toBeTruthy(),
    );
    const text = () => dialog('Add a device').textContent?.replace(/\s+/g, ' ');
    expect(text()).toContain('sams-macbook.local');
    expect(text()).toContain('4821 0937');
    expect(text()).toContain('Works for 2:00');
    expect(sent(app, 'device_pair_start')).toEqual([{ kind: 'android' }]);

    app.engine.pairs(phone);
    await waitFor(() => expect(screen.queryByRole('dialog', { name: 'Add a device' })).toBeNull());
    expect(screen.getByText('Sam’s phone is paired.')).toBeTruthy();
    expect(sent(app, 'device_pair_cancel')).toEqual([]);
    await settle();
    await app.user.click(screen.getByRole('button', { name: 'Undo' }));
    await waitFor(() => expect(sent(app, 'device_remove')).toEqual([{ id: 'd1' }]));
  });

  it('cancels the code when closed, and gives focus back', async () => {
    const app = await devices();
    await add(app);
    await app.user.click(adding().getByRole('button', { name: 'Cancel' }));
    await waitFor(() => expect(sent(app, 'device_pair_cancel')).toHaveLength(1));
    await waitFor(() =>
      expect(document.activeElement).toBe(app.pane.getByRole('button', { name: 'Add a device' })),
    );
  });

  it('offers a new code once one has run out, or has been tried wrong', async () => {
    const app = await devices({ secondsLeft: 1 });
    await add(app);
    await waitFor(() => expect(adding().getByText('This code has run out')).toBeTruthy(), {
      timeout: 2500,
    });
    await app.user.click(adding().getByRole('button', { name: 'New code' }));
    await waitFor(() => expect(sent(app, 'device_pair_start')).toHaveLength(2));
    app.engine.ends();
    await waitFor(() => expect(adding().getByRole('button', { name: 'New code' })).toBeTruthy());
  });

  it('asks for browser access first for an iPad or browser', async () => {
    const app = await devices();
    await add(app);
    await app.user.click(adding().getByRole('radio', { name: 'iPad or browser' }));
    expect(adding().getByText('Browser access is off')).toBeTruthy();
    await app.user.click(adding().getByRole('button', { name: 'Turn on' }));
    await waitFor(() =>
      expect(dialog('Add a device').textContent).toContain('https://sams-macbook.example.ts.net'),
    );
    expect(sent(app, 'device_pair_start').at(-1)).toEqual({ kind: 'browser' });
  });

  it.each([
    ['not_installed', 'Needs Tailscale', 'Tailscale is not installed on this Mac.'],
    ['signed_out', 'Needs Tailscale', 'Tailscale is installed but signed out on this Mac.'],
    ['no_certificates', 'Needs HTTPS certificates', 'certificates are off for your network.'],
    ['port_in_use', 'Tailscale is already in use', 'Something else is being served'],
    ['failed', 'Browser access could not start', 'Check that Tailscale is running'],
  ] as const)('says what to do when Tailscale is %s', async (state, title, what) => {
    const app = await devices({ browser: { enabled: true, state } });
    await add(app);
    await app.user.click(adding().getByRole('radio', { name: 'iPad or browser' }));
    expect(adding().getByText(title)).toBeTruthy();
    expect(dialog('Add a device').textContent).toContain(what);
    expect(adding().getByRole('button', { name: 'Try again' })).toBeTruthy();
  });
});

describe('focus in adding a device', () => {
  const inDialog = () => dialog('Add a device').contains(document.activeElement);

  it('stays in the dialog when the pressed button goes', async () => {
    const app = await devices({ secondsLeft: 1 });
    await add(app);
    await waitFor(() => expect(adding().getByRole('button', { name: 'New code' })).toBeTruthy(), {
      timeout: 2500,
    });
    await settle();
    await app.user.click(adding().getByRole('button', { name: 'New code' }));
    await waitFor(() => expect(adding().getByRole('img')).toBeTruthy());
    expect(inDialog()).toBe(true);
  });

  it('returns to Add a device when it was opened from the command menu', async () => {
    const app = await renderApp();
    await settle();
    await app.user.keyboard('/add a dev');
    await app.user.keyboard('{Enter}');
    await waitFor(() => expect(dialog('Add a device')).toBeTruthy());
    await app.user.keyboard('{Escape}');
    await waitFor(() =>
      expect(document.activeElement).toBe(
        within(dialog('Settings')).getByRole('button', { name: 'Add a device' }),
      ),
    );
  });
});

describe('focus after removing', () => {
  const remove = async (app: Awaited<ReturnType<typeof devices>>, name: string) => {
    await settle();
    await app.user.click(app.pane.getByRole('button', { name: `Remove ${name}` }));
    await app.user.click(within(dialog(`Remove ${name}?`)).getByRole('button', { name: 'Remove' }));
  };

  it('goes to the next device’s Remove, else to Add a device', async () => {
    const app = await devices({ paired: [phone, tablet] });
    await remove(app, 'Sam’s phone');
    await waitFor(() =>
      expect(document.activeElement).toBe(
        app.pane.getByRole('button', { name: 'Remove Sam’s iPad' }),
      ),
    );
    await remove(app, 'Sam’s iPad');
    await waitFor(() =>
      expect(document.activeElement).toBe(app.pane.getByRole('button', { name: 'Add a device' })),
    );
  });

  it('is not lost when Undo takes a new device back', async () => {
    const app = await devices();
    await add(app);
    app.engine.pairs(phone);
    await waitFor(() => expect(screen.getByText('Sam’s phone is paired.')).toBeTruthy());
    await settle();
    await app.user.click(screen.getByRole('button', { name: 'Undo' }));
    await waitFor(() =>
      expect(document.activeElement).toBe(app.pane.getByRole('button', { name: 'Add a device' })),
    );
  });
});

describe('devices while the Mac does not answer', () => {
  it('shows the Mac as not answering, with everything off', async () => {
    const app = await renderApp({ device: PHONE });
    app.engine.stop();
    await waitFor(() => expect(screen.getByText('Your Mac is not answering.')).toBeTruthy());
    await app.user.click(screen.getByRole('button', { name: 'Settings' }));
    await app.user.click(within(dialog('Settings')).getByRole('button', { name: 'Devices' }));
    const pane = within(dialog('Settings'));
    await waitFor(() =>
      expect(dialog('Settings').textContent).toContain('The engine. Not answering.'),
    );
    expect(pane.getByText('Changes are off until your Mac answers.')).toBeTruthy();
    expect(pane.getByRole('button', { name: 'Add a device' }).hasAttribute('disabled')).toBe(true);
    expect(pane.getByRole('switch', { name: 'Browser access' }).hasAttribute('disabled')).toBe(
      true,
    );
    expect(dialog('Settings').textContent).not.toContain('Could not reach your Mac.');
  });
});

describe('finding devices', () => {
  it.each(['pair', 'phone', 'iPad', 'connect'])('finds Add a device by “%s”', async (word) => {
    const app = await renderApp();
    await settle();
    await app.user.keyboard(`/${word}`);
    const listed = screen
      .getAllByRole('option')
      .filter((o) => o.textContent?.includes('Add a device'));
    expect(listed).toHaveLength(1);
  });

  it('lists Add a device once in the command menu', async () => {
    const app = await renderApp();
    await settle();
    await app.user.keyboard('/add a device');
    // Matched letters are marked one by one, so the words are read from the text.
    const listed = screen
      .getAllByRole('option')
      .filter((o) => o.textContent?.includes('Add a device'));
    expect(listed).toHaveLength(1);
  });

  it('has search entries in Settings and commands', async () => {
    const app = await renderApp();
    await app.user.click(screen.getByRole('button', { name: 'Settings' }));
    await app.user.type(screen.getByRole('searchbox'), 'browser acc');
    await app.user.click(screen.getByRole('button', { name: /^Browser access/ }));
    expect(await screen.findByRole('switch', { name: 'Browser access' })).toBeTruthy();
    await app.user.click(screen.getByRole('button', { name: 'Done' }));
    await settle();
    await app.user.keyboard('/add a dev');
    await app.user.keyboard('{Enter}');
    await waitFor(() => expect(dialog('Add a device')).toBeTruthy());
  });
});

describe('a phone with its own samples', () => {
  it('offers to connect from Devices, and can keep the samples', async () => {
    const app = await renderApp(
      {
        device: { ...PHONE, role: 'samples', engineName: null },
        engine: { sandbox: true, platform: 'android' },
      },
      390,
    );
    expect(screen.getByText('Sample data on this phone')).toBeTruthy();
    await app.user.click(screen.getByRole('button', { name: 'More' }));
    await app.user.click(screen.getByRole('menuitem', { name: 'Settings' }));
    await app.user.click(within(dialog('Settings')).getByRole('button', { name: 'Devices' }));
    expect(dialog('Settings').textContent).toContain('Using its own sample data.');
    await app.user.click(within(dialog('Settings')).getByRole('button', { name: 'Connect' }));
    expect(await screen.findByRole('heading', { name: 'Connect to your Mac' })).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Mail' })).toBeNull();
    await settle();
    await app.user.click(screen.getByRole('button', { name: 'Keep using samples' }));
    expect(screen.queryByRole('heading', { name: 'Connect to your Mac' })).toBeNull();
    expect(screen.getByRole('button', { name: 'Mail' })).toBeTruthy();
  });
});
