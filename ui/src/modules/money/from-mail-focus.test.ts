/** Statements from Mail: where the keyboard is left, and what a search says of itself. */
import { screen, waitFor, within } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { type FakeOptions, fakeEngine } from '../../test/fake-engine';
import { dialog, places, renderApp, settle } from '../../test/render';
import { drag, sized } from '../../test/touch';

type App = Awaited<ReturnType<typeof renderApp>>;
const text = (el: Element) => el.textContent?.replace(/\s+/g, ' ') ?? '';
const on = (more: { slow?: boolean } = {}) => ({
  money: { slow: more.slow, mail: { allowed: true, found: 'some' as const } },
});
const settings = () => dialog('Settings');

/** Settings, on Transactions' own subpage for Mail. */
async function subpage(options: FakeOptions, engine?: ReturnType<typeof fakeEngine>, width = 1440) {
  const app = await renderApp({ modules: ['mail', 'money'], ...options }, width, engine);
  await app.user.click(within(places()).getByRole('button', { name: /^Transactions/ }));
  await app.user.click(
    await screen.findByRole('button', { name: 'Accounts, statements and categories' }),
  );
  await app.user.click(
    await within(settings()).findByRole('button', { name: /^Statements from Mail/ }),
  );
  await waitFor(() => expect(row(CARDS)).toBeTruthy());
  return app;
}
const CARDS = 'cards@harbourbank.example';
const NORTHWAY = 'no-reply@northway.example';
const row = (address: string) =>
  within(settings()).getByText(address).closest<HTMLElement>('.tx-sender')!;
const use = (address: string) =>
  within(settings()).getByRole('switch', { name: `Statements from ${address}` });
const button = (name: string) =>
  within(settings()).getByRole('button', { name }) as HTMLButtonElement;
async function approve(app: App, address: string) {
  app.engine.money.act('mail_sender', { address, on: true, back: 'three' });
  app.engine.money.settle();
  app.engine.changed();
  await waitFor(() => expect(use(address).getAttribute('aria-checked')).toBe('true'));
  await settle();
}
async function openSender(app: App, address: string) {
  await app.user.click(within(row(address)).getByRole('button', { name: /Last / }));
  await waitFor(() => expect(within(dialog(address)).getByText('Latest subject')).toBeTruthy());
  return dialog(address);
}
/** The switch of the sender, in the group it went to, has the keyboard. */
const kept = (address: string, checked: 'true' | 'false') =>
  waitFor(() => {
    expect(use(address).getAttribute('aria-checked')).toBe(checked);
    expect(document.activeElement).toBe(use(address));
  });

beforeEach(() => localStorage.clear());

describe('the keyboard stays with a sender that moves', () => {
  it('after it is turned on with its switch and how far back', async () => {
    const app = await subpage(on());
    await app.user.click(use(NORTHWAY));
    await app.user.click(within(dialog('How far back?')).getByRole('button', { name: '3 months' }));
    await waitFor(() => expect(text(settings())).toContain('Approved senders (1)'));
    await kept(NORTHWAY, 'true');
  });

  it('after it is turned off with Space, unfolding where it went', async () => {
    const app = await subpage(on());
    await approve(app, NORTHWAY);
    use(NORTHWAY).focus();
    await app.user.keyboard(' ');
    await waitFor(() => expect(text(settings())).toContain('Turned off (1)'));
    await kept(NORTHWAY, 'false');
    expect(use(NORTHWAY).closest('details')?.open).toBe(true);
  });

  it('leaves the fold shut for a press of the mouse, and rests on its line', async () => {
    const app = await subpage(on());
    await approve(app, NORTHWAY);
    await app.user.click(use(NORTHWAY));
    await waitFor(() => expect(document.activeElement?.tagName).toBe('SUMMARY'));
    expect(document.activeElement?.closest('details')?.open).toBe(false);
  });

  it('after Turn on in its window', async () => {
    const app = await subpage(on());
    const window = await openSender(app, NORTHWAY);
    within(window).getByRole('button', { name: 'Turn on' }).focus();
    await app.user.keyboard('{Enter}');
    await waitFor(() => expect(text(settings())).toContain('Approved senders (1)'));
    await kept(NORTHWAY, 'true');
  });

  it('after Turn off in its window', async () => {
    const app = await subpage(on());
    await approve(app, NORTHWAY);
    const window = await openSender(app, NORTHWAY);
    within(window).getByRole('button', { name: 'Turn off' }).focus();
    await app.user.keyboard('{Enter}');
    await waitFor(() => expect(text(settings())).toContain('Turned off (1)'));
    await kept(NORTHWAY, 'false');
  });
});

describe('the keyboard stays on what starts a run', () => {
  async function pressed(app: App, name: string, method: string) {
    button(name).focus();
    await app.user.keyboard('{Enter}');
    await waitFor(() => expect(button(name).getAttribute('aria-disabled')).toBe('true'));
    // A button that is off would drop the keyboard, so it only says that it is.
    expect(button(name).disabled).toBe(false);
    expect(document.activeElement).toBe(button(name));
    await app.user.keyboard('{Enter}');
    await settle();
    expect(
      app.engine.calls.filter((c) => (c.params as { name?: string })?.name === method),
    ).toHaveLength(1);
  }

  it('Check now', async () => {
    const app = await subpage(on({ slow: true }));
    await approve(app, CARDS);
    await pressed(app, 'Check now', 'mail_check');
  });

  it('Search', async () => {
    const app = await subpage(on({ slow: true }));
    await pressed(app, 'Find new senders', 'mail_find');
  });
});

describe('stepping through senders in the window', () => {
  const ticked = (window: HTMLElement) =>
    within(window)
      .getAllByRole('radio')
      .find((r) => r.getAttribute('aria-checked') === 'true');
  const group = () =>
    [...row(CARDS).parentElement!.querySelectorAll('.tx-sender b')].map((b) => b.textContent!);

  it('keeps one chip looking picked where a chip had the keyboard', async () => {
    const app = await subpage(on());
    const first = group()[0]!;
    const window = await openSender(app, first);
    await app.user.click(within(window).getByRole('radio', { name: '6 months' }));
    await app.user.keyboard('j');
    await waitFor(() => expect(text(window)).toContain('2 of 3'));
    await waitFor(() => expect(document.activeElement).toBe(ticked(window)));
  });

  it('gives the keyboard back to the row of the sender last shown', async () => {
    const app = await subpage(on());
    const [first, second] = group();
    const window = await openSender(app, first!);
    await app.user.click(within(window).getByRole('button', { name: 'Next sender' }));
    await app.user.keyboard('{Escape}');
    await waitFor(() =>
      expect(document.activeElement).toBe(row(second!).querySelector('.tx-open')),
    );
  });
});

describe('the window on a phone', () => {
  let unsize: () => void;
  beforeEach(() => {
    unsize = sized();
  });
  afterEach(() => unsize());

  const LEFT: [number, number][] = [
    [300, 300],
    [285, 300],
    [120, 302],
  ];
  const RIGHT: [number, number][] = [
    [100, 300],
    [115, 300],
    [290, 302],
  ];

  it('turns to the next sender and back with a sideways swipe, and stops at the ends', async () => {
    const app = await subpage(on(), undefined, 390);
    const [first, second] = [...row(CARDS).parentElement!.querySelectorAll('.tx-sender b')].map(
      (b) => b.textContent!,
    );
    await app.user.click(within(row(first!)).getByRole('button', { name: /Last / }));
    const window = () => document.querySelector<HTMLElement>('.appdialog')!;
    await waitFor(() => expect(window().querySelector('h2')?.textContent).toBe(first));
    const swipe = (points: [number, number][]) =>
      drag(window().querySelector('.mbody .mc')!, points);

    // Nothing before the first.
    swipe(RIGHT);
    await new Promise((r) => setTimeout(r, 260));
    expect(text(window())).toContain('1 of 3');

    swipe(LEFT);
    await waitFor(() => expect(text(window())).toContain('2 of 3'));
    expect(window().querySelector('h2')?.textContent).toBe(second);
    // The keyboard is still in the window.
    await waitFor(() => expect(window().contains(document.activeElement)).toBe(true));

    swipe(RIGHT);
    await waitFor(() => expect(text(window())).toContain('1 of 3'));
    expect(window().querySelectorAll('.mbody')).toHaveLength(1);
  });
});

describe('a search for new senders', () => {
  it('counts on from what the engine says, and names no sender', async () => {
    const options = on();
    const engine = fakeEngine({ modules: ['mail', 'money'], ...options });
    const send = engine.transport.send;
    engine.transport.send = async (method, params) => {
      const reply = await send(method, params);
      if (method !== 'module_query' || (params as { name: string }).name !== 'mail') return reply;
      const run = { at: 0, of: 0, started: '2026-12-26T09:00', seconds: 95 };
      return { ...(reply as object), busy: 'finding', run };
    };
    await subpage(options, engine);
    await waitFor(() => expect(text(settings())).toMatch(/1 min 3[5-7] s so far/));
    expect(text(settings())).toContain('Searching your mail for new senders');
    expect(text(settings())).not.toContain('sender 0');
  });
});
