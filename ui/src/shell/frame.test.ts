import { fireEvent, screen, waitFor, within } from '@testing-library/svelte';
import { afterEach, describe, expect, it } from 'vitest';
import { registry } from '../modules';
import { type FakeOptions, fakeEngine } from '../test/fake-engine';
import {
  dialog,
  mailInDialog,
  places,
  renderApp as renderReal,
  settle,
  waitingList,
} from '../test/render';
import { sized } from '../test/touch';

/** Mail's items are the dialog's sample here. */
const renderApp = (options: FakeOptions = {}, width = 1440, engine = fakeEngine(options)) =>
  renderReal(options, width, engine, mailInDialog);

const scroller = () => document.getElementById('scroll')!;
const scrollTo = (y: number) => {
  scroller().scrollTop = y;
  fireEvent.scroll(scroller());
};
const tab = (name: RegExp | string) => within(places()).getByRole('button', { name });
const toast = () => document.querySelector<HTMLElement>('.toast');

let restore: (() => void) | undefined;
afterEach(() => {
  restore?.();
  restore = undefined;
});

/** A finger or a mouse drawn over the toast. */
function pull(on: Element, ...points: [number, number][]) {
  let time = 1000;
  const send = (type: string, [x, y]: [number, number], isPrimary = true) => {
    const event = new MouseEvent(type, { bubbles: true, clientX: x, clientY: y });
    Object.defineProperties(event, { timeStamp: { value: time }, isPrimary: { value: isPrimary } });
    fireEvent(on, event);
    time += 100;
  };
  send('pointerdown', points[0]!);
  // Another finger landing far away changes nothing.
  send('pointerdown', [900, 900], false);
  for (const point of points.slice(1)) send('pointermove', point);
  send('pointerup', points.at(-1)!);
}

async function turnMailOff(width: number) {
  const app = await renderApp({}, width);
  if (width < 700) {
    await app.user.click(tab('More'));
    await app.user.click(screen.getByRole('menuitem', { name: 'Settings' }));
  } else await app.user.click(screen.getByRole('button', { name: 'Settings' }));
  await app.user.click(within(dialog('Settings')).getByRole('button', { name: 'Mail' }));
  await app.user.click(screen.getByRole('switch', { name: 'Mail module' }));
  await screen.findByText('Mail turned off.');
  return app;
}

describe('the header on a phone', () => {
  it('has one heading, a bar with Search and a small title for when it has gone', async () => {
    await renderApp({}, 390);
    expect(screen.getAllByRole('heading', { level: 1 })).toHaveLength(1);
    const bar = document.querySelector<HTMLElement>('.topbar')!;
    expect(scroller().contains(document.querySelector('.band'))).toBe(true);
    expect(within(bar).getByRole('button', { name: 'Search and commands' }).id).toBe('searchbtn');
    expect(bar.querySelector('b')?.textContent).toBe('Today');
    expect(bar.classList.contains('on')).toBe(false);

    const h1 = screen.getByRole('heading', { level: 1 });
    h1.getBoundingClientRect = () => ({ bottom: 20 }) as DOMRect;
    bar.getBoundingClientRect = () => ({ bottom: 56 }) as DOMRect;
    scrollTo(80);
    await waitFor(() => expect(bar.classList.contains('on')).toBe(true));
  });

  it('keeps the header outside the scroller on a wide screen', async () => {
    await renderApp();
    expect(document.querySelector('.topbar')).toBeNull();
    expect(scroller().contains(document.querySelector('.band'))).toBe(false);
    expect(document.querySelector('.fab')).toBeNull();
  });
});

describe('filters on a phone', () => {
  it('are one radio group of chips, and the chosen one is brought into view', async () => {
    // No module has a plain list with filters now, so one is given them.
    const screens = registry.map((m) =>
      m.id === 'money'
        ? {
            ...m,
            screen: undefined,
            list: () => ({
              count: '',
              filters: ['All', 'Unread'],
              sections: [],
              empty: { title: 'Nothing here', text: '' },
            }),
          }
        : m,
    );
    const { user } = await renderReal({}, 390, undefined, screens);
    await user.click(tab('Transactions'));
    const group = screen.getByRole('radiogroup', { name: 'Show' });
    const row = group.parentElement!;
    const [all, unread] = within(group).getAllByRole('radio');
    expect(document.querySelector('select')).toBeNull();
    row.getBoundingClientRect = () => ({ left: 0, right: 390 }) as DOMRect;
    unread!.getBoundingClientRect = () => ({ left: 400, right: 480 }) as DOMRect;
    row.scrollLeft = 0;
    all!.focus();
    await user.keyboard('{ArrowRight}');
    expect(unread!.getAttribute('aria-checked')).toBe('true');
    expect(document.activeElement).toBe(unread);
    await waitFor(() => expect(row.scrollLeft).toBe(106));
  });
});

describe('the New button on a phone', () => {
  it('opens the menu on Home, and gets focus back', async () => {
    const { user } = await renderApp({}, 390);
    const fab = screen.getByRole('button', { name: 'New' });
    expect(fab.classList.contains('fab')).toBe(true);
    await user.click(fab);
    expect(screen.getByRole('menuitem', { name: 'Add statements' })).toBeTruthy();
    await user.keyboard('{Escape}');
    await waitFor(() => expect(document.activeElement).toBe(fab));
  });

  it("opens a module's form at once, under its full name", async () => {
    const { user } = await renderApp({ modules: ['mail', 'apply'] }, 390);
    await user.click(tab('Auto Apply'));
    const fab = screen.getByRole('button', { name: 'Add links' });
    expect(fab.textContent?.trim()).toBe('Add links');
    await user.click(fab);
    expect(dialog().querySelector('input, textarea')).not.toBeNull();
    await settle();
    await user.keyboard('{Escape}{Escape}');
    await waitFor(() => expect(document.activeElement).toBe(fab));
  });

  it('gets out of the way going down, and comes back going up, however slowly', async () => {
    await renderApp({}, 390);
    const fab = document.querySelector<HTMLElement>('.fab')!;
    const away = () => fab.classList.contains('away');
    scrollTo(0);
    for (const y of [30, 34, 38, 42, 46]) scrollTo(y);
    await waitFor(() => expect(away()).toBe(true));
    expect(fab.inert).toBe(true);
    scrollTo(200);
    for (const y of [196, 192, 188, 184]) scrollTo(y);
    await waitFor(() => expect(away()).toBe(false));
    scrollTo(300);
    await waitFor(() => expect(away()).toBe(true));
    scrollTo(5);
    await waitFor(() => expect(away()).toBe(false));
  });

  it('says why when changes are off', async () => {
    const { user, engine } = await renderApp({}, 390);
    engine.drop();
    await user.click(tab('Transactions'));
    await screen.findByText(/Showing what was last known/);
    const fab = screen.getByRole('button', { name: 'Add statements' });
    expect(fab.getAttribute('aria-disabled')).toBe('true');
    await user.click(fab);
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(toast()?.textContent).toContain('Changes are off until the engine answers.');
  });
});

describe('tabs on a phone', () => {
  it('counts what is waiting, aloud too', async () => {
    await renderApp({}, 390);
    const home = tab(/^Home, \d+ waiting$/);
    expect(home.querySelector('.badge')?.textContent).toMatch(/^\d+$/);
  });

  it('goes to the top when the current one is pressed, and keeps each place', async () => {
    const { user } = await renderApp({}, 390);
    scrollTo(120);
    await user.click(tab('Mail'));
    await waitFor(() => expect(scroller().classList.contains('enter')).toBe(true));
    expect(scroller().scrollTop).toBe(0);
    await user.click(tab(/^Home/));
    await waitFor(() => expect(scroller().scrollTop).toBe(120));
    const asked: unknown[] = [];
    scroller().scrollTo = ((to: unknown) => asked.push(to)) as typeof Element.prototype.scrollTo;
    await user.click(tab(/^Home/));
    expect(asked).toEqual([{ top: 0, behavior: 'smooth' }]);
  });
});

describe('turning a module off in Settings', () => {
  it.each([1440, 900])('says so inside the dialog at %i wide', async (width) => {
    const { user } = await turnMailOff(width);
    expect(toast()?.closest('.spane')).not.toBeNull();
    expect(screen.getAllByText('Mail turned off.')).toHaveLength(1);
    await user.click(screen.getByRole('button', { name: 'Dismiss' }));
    await waitFor(() => expect(toast()).toBeNull());
  });

  it('says so inside the screen on a phone, with Dismiss for a screen reader', async () => {
    await turnMailOff(390);
    expect(dialog('Settings').contains(toast())).toBe(true);
    expect(screen.getByRole('button', { name: 'Dismiss' }).classList.contains('sr')).toBe(true);
  });

  it('is centred on the window once another dialog is over it', async () => {
    await turnMailOff(1440);
    await settle();
    window.talaria?.handleBack();
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    expect(toast()?.closest('.toasts')?.classList.contains('inline')).toBe(false);
  });
});

describe('a toast dragged', () => {
  it.each([
    ['sideways', [200, 0]],
    ['down', [0, 60]],
  ] as const)('%s goes', async (_, [x, y]) => {
    restore = sized(52, 360);
    await turnMailOff(1440);
    pull(toast()!, [10, 10], [10 + x / 4, 10 + y / 4], [10 + x, 10 + y]);
    await waitFor(() => expect(toast()).toBeNull());
  });

  it('a little, or by its Undo, stays', async () => {
    restore = sized(52, 360);
    await turnMailOff(390);
    pull(toast()!, [10, 10], [30, 10], [40, 10]);
    expect(toast()?.style.transform).toBe('');
    pull(screen.getByRole('button', { name: 'Undo' }), [10, 10], [100, 10], [300, 10]);
    expect(toast()).not.toBeNull();
  });

  it('by two fingers on a trackpad goes', async () => {
    await turnMailOff(1440);
    fireEvent.wheel(toast()!, { deltaX: 90, deltaY: 0 });
    await waitFor(() => expect(toast()).toBeNull());
  });
});

describe('a toast while a menu is open on a phone', () => {
  it('sits in the sheet, after its rows', async () => {
    const { user } = await turnMailOff(390);
    window.talaria?.handleBack();
    window.talaria?.handleBack();
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    await user.click(tab('More'));
    expect(toast()?.closest('.menu')).not.toBeNull();
    expect(document.querySelectorAll('.toasts')).toHaveLength(1);
  });
});

describe("a toast in an item's dialog", () => {
  it('goes below the footer on a wide screen, so no button moves', async () => {
    const { user } = await renderApp();
    await user.click(waitingList().getByRole('button', { name: /^Reply to Ada Vale/ }));
    await user.click(screen.getByRole('button', { name: 'Archive' }));
    await screen.findByText('Archived Ada Vale.');
    expect(toast()?.closest('.toasts')?.previousElementSibling?.classList.contains('mf')).toBe(
      true,
    );
  });
});

describe('Mail on a phone', () => {
  it('has a pencil by its search field, and no button over its rows', async () => {
    const { user } = await renderReal({}, 390);
    await user.click(tab('Mail'));
    expect(document.querySelector('.fab')).toBeNull();
    await user.click(screen.getByRole('button', { name: 'Write a mail' }));
    expect(dialog().querySelector('input, textarea')).not.toBeNull();
  });
});
