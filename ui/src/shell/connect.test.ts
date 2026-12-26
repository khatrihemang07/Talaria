/** Connecting a phone, iPad or browser to the Mac. */
import { screen, waitFor, within } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import { MAC, PHONE } from '../test/fake-engine';
import { places, renderApp } from '../test/render';

const phone = { ...PHONE, role: 'none', engineName: null } as const;
const web = { platform: 'web', name: 'This browser', role: 'none', canPair: true } as const;
const names = () =>
  within(places())
    .getAllByRole('button')
    // A tab's badge comes before its name, a sidebar's count after it.
    .map((b) =>
      b.textContent
        ?.trim()
        .replace(/^\d+|\d+$/g, '')
        .trim(),
    );
const title = () => screen.queryByRole('heading', { name: 'Connect to your Mac' });

describe('a phone that is not connected', () => {
  it('gives the steps and shows no modules, then connects by scanning', async () => {
    const { user, engine } = await renderApp({ device: phone }, 390);
    expect(title()).toBeTruthy();
    expect(
      screen.getAllByRole('listitem').map((i) => i.textContent?.trim().replace(/^\d\s*/, '')),
    ).toEqual([
      'Open Talaria on your Mac',
      'Go to Settings, then Devices',
      'Choose Add a device',
      'Scan the code it shows',
    ]);
    expect(names()).toEqual(['Home', 'More']);
    expect(screen.queryByRole('textbox')).toBeNull();
    expect(screen.queryByRole('button', { name: 'Keep using samples' })).toBeNull();
    expect(engine.calls.some((c) => c.method === 'home')).toBe(false);

    await user.click(screen.getByRole('button', { name: 'Scan the code' }));
    expect(await screen.findByText(`Connected to ${MAC}.`)).toBeTruthy();
    await waitFor(() => expect(names()).toEqual(['Home', 'Mail', 'Transactions', 'More']));
  });

  it('takes a typed address and code, and says beside them what is wrong', async () => {
    const { user } = await renderApp(
      { device: phone, refuses: 'That is not the code on your Mac. 2 tries left.' },
      390,
    );
    await user.click(screen.getByRole('button', { name: 'Type it instead' }));
    const address = screen.getByRole('textbox', { name: 'Address' });
    const code = screen.getByRole('textbox', { name: 'Code' });
    expect(document.activeElement).toBe(address);
    const connect = screen.getByRole('button', { name: 'Connect' });

    await user.click(connect);
    expect(screen.getByRole('alert').textContent).toBe('Enter the address shown on your Mac.');
    expect(document.activeElement).toBe(address);
    await user.type(address, 'sams-macbook.local');
    await user.type(code, '4821');
    await user.click(connect);
    expect(screen.getByRole('alert').textContent).toBe('The code has 8 digits.');
    await user.type(code, ' 0937');
    await user.click(connect);
    await waitFor(() =>
      expect(screen.getByRole('alert').textContent).toBe(
        'That is not the code on your Mac. 2 tries left.',
      ),
    );
    expect(code.getAttribute('aria-invalid')).toBe('true');
    expect(document.activeElement).toBe(code);
  });

  it('says it was removed, and returns here when removed while open', async () => {
    const { engine } = await renderApp({ device: PHONE }, 390);
    expect(title()).toBeNull();
    engine.remove();
    await waitFor(() => expect(title()).toBeTruthy());
    expect(
      screen.getByText(`This device was removed from ${MAC}. Its saved copy has been erased.`),
    ).toBeTruthy();
    expect(names()).toEqual(['Home', 'More']);
  });
});

describe('connecting from the keyboard', () => {
  it('leaves the focus on Home once the code has connected', async () => {
    const { user } = await renderApp({ device: web }, 800);
    await user.type(screen.getByRole('textbox', { name: 'Code' }), '48210937{Enter}');
    expect(await screen.findByText(`Connected to ${MAC}.`)).toBeTruthy();
    await waitFor(() =>
      expect(document.activeElement).toBe(within(places()).getByRole('button', { name: /Home/ })),
    );
  });
});

describe('a browser that is not connected', () => {
  it('asks for the code only', async () => {
    const { user } = await renderApp({ device: web }, 800);
    expect(title()).toBeTruthy();
    expect(screen.queryByRole('textbox', { name: 'Address' })).toBeNull();
    expect(screen.queryByRole('button', { name: 'Scan the code' })).toBeNull();
    await user.type(screen.getByRole('textbox', { name: 'Code' }), '48210937');
    await user.click(screen.getByRole('button', { name: 'Connect' }));
    expect(await screen.findByText(`Connected to ${MAC}.`)).toBeTruthy();
  });
});
