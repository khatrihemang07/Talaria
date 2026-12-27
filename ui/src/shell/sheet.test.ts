import { screen, waitFor, within } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { type FakeOptions, fakeEngine } from '../test/fake-engine';
import { dialog, mailInDialog, places, renderApp as renderReal, waitingList } from '../test/render';
import { drag, sized } from '../test/touch';
import type { ModalController } from './modal-controller.svelte';
import { PageTurner } from './turn.svelte';

/** Mail's items are the dialog's sample here. */
const renderApp = (options: FakeOptions = {}, width = 1440, engine = fakeEngine(options)) =>
  renderReal(options, width, engine, mailInDialog);

let unsize: () => void;
beforeEach(() => {
  unsize = sized();
});
afterEach(() => unsize());

const PULL: [number, number][] = [
  [200, 300],
  [200, 312],
  [200, 420],
  [200, 560],
  [200, 640],
];
const NUDGE: [number, number][] = [
  [200, 300],
  [200, 312],
  [200, 340],
];
const gone = () => waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
const heading = () => within(dialog()).getByRole('heading', { level: 2 }).textContent;

async function openMail(width = 390) {
  const { user } = await renderApp({}, width);
  await user.click(waitingList().getByRole('button', { name: /^Reply to Ada Vale/ }));
  return user;
}

describe('a sheet on a phone', () => {
  it('closes when its content is pulled down', async () => {
    await openMail();
    drag(dialog().querySelector('.mc')!, PULL);
    await gone();
  });

  it('stays after a small slow pull', async () => {
    await openMail();
    drag(dialog().querySelector('.mh')!, NUDGE, 300);
    await new Promise((r) => setTimeout(r, 20));
    expect(dialog().style.transform).toBe('');
  });

  it('leaves content that is scrolled down to scroll', async () => {
    await openMail();
    const body = dialog().querySelector('.mbody')!;
    (body as HTMLElement).style.overflowY = 'auto';
    body.scrollTop = 80;
    drag(dialog().querySelector('.mc')!, PULL);
    await new Promise((r) => setTimeout(r, 20));
    expect(screen.queryByRole('dialog')).not.toBeNull();
  });

  it('closes a menu the same way', async () => {
    const { user } = await renderApp({}, 390);
    await user.click(within(places()).getByRole('button', { name: 'More' }));
    drag(screen.getByRole('menuitem', { name: 'Settings' }), PULL);
    await gone();
  });

  it('turns to the next item and back with a sideways swipe, and stops at the ends', async () => {
    await openMail();
    const first = heading();
    const [left, right]: [number, number][][] = [
      [
        [300, 300],
        [285, 300],
        [120, 302],
      ],
      [
        [100, 300],
        [115, 300],
        [290, 302],
      ],
    ];
    const position = () => dialog().querySelector('.pos')?.textContent;
    const total = Number(position()?.split(' of ')[1]);
    expect(total).toBeGreaterThan(1);
    const at = Number(position()?.split(' of ')[0]);
    const [there, back] = at < total ? [left, right] : [right, left];
    drag(dialog().querySelector('.mc')!, there!);
    await waitFor(() => expect(heading()).not.toBe(first));
    drag(dialog().querySelector('.mc')!, back!);
    await waitFor(() => expect(heading()).toBe(first));
  });

  it('takes no press or key while the page is still turning', async () => {
    const { user, engine } = await renderApp({}, 390);
    await user.click(waitingList().getByRole('button', { name: /^Reply to Ada Vale/ }));
    const title = heading();
    const at = Number(dialog().querySelector('.pos')?.textContent?.split(' of ')[0]);
    const swipe: [number, number][] =
      at === 1
        ? [
            [300, 300],
            [285, 300],
            [120, 302],
          ]
        : [
            [100, 300],
            [115, 300],
            [290, 302],
          ];
    drag(dialog().querySelector('.mc')!, swipe);
    const act = vi.spyOn(engine.transport, 'send');
    await user.click(screen.getByRole('button', { name: 'Archive' }));
    await user.keyboard('{Enter}{j}{k}');
    expect(act.mock.calls.filter(([method]) => method === 'module_act')).toEqual([]);
    await waitFor(() => expect(heading()).not.toBe(title));
    expect(Number(dialog().querySelector('.pos')?.textContent?.split(' of ')[0])).toBe(
      at === 1 ? 2 : at - 1,
    );
  });

  it('does nothing of the kind on a wider screen', async () => {
    await openMail(900);
    drag(dialog().querySelector('.mc')!, PULL);
    await new Promise((r) => setTimeout(r, 20));
    expect(screen.queryByRole('dialog')).not.toBeNull();
  });

  it('is felt when an action is done', async () => {
    const haptic = vi.fn();
    window.TalariaAndroid = { haptic };
    const user = await openMail();
    await user.click(screen.getByRole('button', { name: 'Archive' }));
    await waitFor(() => expect(haptic).toHaveBeenCalledWith('done'));
    delete window.TalariaAndroid;
  });
});

describe('a page turning while the list changes', () => {
  const turnTo = async (after: string[]) => {
    const step = vi.fn();
    const modal = { queue: { list: 'all', keys: ['a', 'b', 'c'], at: 1 }, turning: false, step };
    const turner = new PageTurner(modal as unknown as ModalController);
    turner.start();
    turner.end(1);
    modal.queue = { list: 'all', keys: after, at: after.indexOf('b') };
    await new Promise((r) => setTimeout(r, 260));
    expect(modal.turning).toBe(false);
    return step.mock.calls;
  };

  it('lands on the item it was turning to, wherever that is now', async () => {
    expect(await turnTo(['b', 'x', 'c'])).toEqual([[2]]);
  });
  it('stays where it is when that item has gone', async () => {
    expect(await turnTo(['a', 'b'])).toEqual([]);
  });
});
