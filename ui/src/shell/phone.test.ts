import { screen, waitFor, within } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import { type FakeOptions, fakeEngine } from '../test/fake-engine';
import { dialog, mailInDialog, places, renderApp as renderReal, waitingList } from '../test/render';
import { keepCaretVisible } from './caret';

/** Mail's items are the dialog's sample here. */
const renderApp = (options: FakeOptions = {}, width = 1440, engine = fakeEngine(options)) =>
  renderReal(options, width, engine, mailInDialog);

const resize = (width: number) => {
  window.innerWidth = width;
  window.dispatchEvent(new Event('resize'));
};
const tick = () => new Promise((r) => setTimeout(r, 0));

describe('a change of layout', () => {
  it('keeps the open item, its draft and the page underneath', async () => {
    const { user } = await renderApp({}, 390);
    await user.click(waitingList().getByRole('button', { name: /^Reply to Ada Vale/ }));
    await user.click(screen.getByRole('button', { name: 'Reply' }));
    await user.type(screen.getByRole('textbox', { name: 'Your reply' }), 'Friday');
    for (const width of [915, 390]) {
      resize(width);
      await tick();
      const box = screen.getByRole('textbox', { name: 'Your reply' }) as HTMLTextAreaElement;
      expect(box.value).toBe('Friday');
      expect(document.activeElement).toBe(box);
      expect(screen.getByRole('heading', { level: 1, hidden: true }).textContent).toBe(
        'Saturday 26 December',
      );
    }
  });
});

describe('large system text', () => {
  it('lets the header grow with its words', async () => {
    await renderApp({}, 360);
    const band = document.querySelector<HTMLElement>('.band')!;
    expect(band.style.height).toBe('');
    expect(band.style.minHeight).not.toBe('');
  });
});

describe('switching a module on', () => {
  it('says only that it is on, on any device', async () => {
    const { user } = await renderApp({}, 390);
    await user.click(within(places()).getByRole('button', { name: 'More' }));
    await user.click(screen.getByRole('menuitem', { name: 'Settings' }));
    await user.click(within(dialog('Settings')).getByRole('button', { name: 'Mail' }));
    await user.click(screen.getByRole('switch', { name: 'Mail module' }));
    await user.click(screen.getByRole('switch', { name: 'Mail module' }));
    await waitFor(() => expect(screen.getByText('Mail is on.')).toBeTruthy());
  });
});

describe('a settings row with a switch', () => {
  it('is switched by pressing anywhere on it, and has one control', async () => {
    const { user, engine } = await renderApp();
    await user.click(screen.getByRole('button', { name: 'Settings' }));
    await user.click(within(dialog('Settings')).getByRole('button', { name: 'Appearance' }));
    await user.click(screen.getByText('Follow the time of day'));
    await waitFor(() => expect(engine.settings.scene).toBe('follow'));
    const row = screen.getByText('Follow the time of day').closest('.set')!;
    expect(row.querySelectorAll('button, [role="switch"], input')).toHaveLength(1);
  });
});

describe('the caret in a growing field', () => {
  it('is scrolled into view above what covers the bottom of the sheet', () => {
    const scroller = document.createElement('div');
    scroller.style.overflowY = 'auto';
    const field = document.createElement('textarea');
    scroller.append(field);
    document.body.append(scroller);
    const box = (top: number, bottom: number) => () => ({ top, bottom }) as DOMRect;
    scroller.getBoundingClientRect = box(100, 400);
    field.getBoundingClientRect = box(500, 700);
    field.focus();

    keepCaretVisible(field);
    expect(scroller.scrollTop).toBeGreaterThan(100);

    const before = scroller.scrollTop;
    field.getBoundingClientRect = box(40, 700);
    keepCaretVisible(field);
    expect(scroller.scrollTop).toBeLessThan(before);
    scroller.remove();
  });

  it('shows the whole field and its button where there is room for them', () => {
    const scroller = document.createElement('div');
    scroller.style.overflowY = 'auto';
    const compose = document.createElement('div');
    compose.className = 'compose';
    const field = document.createElement('textarea');
    compose.append(field);
    scroller.append(compose);
    document.body.append(scroller);
    const box = (top: number, bottom: number) => () => ({ top, bottom }) as DOMRect;
    scroller.getBoundingClientRect = box(100, 400);
    compose.getBoundingClientRect = box(360, 460);
    field.getBoundingClientRect = box(360, 450);
    field.focus();

    keepCaretVisible(field);
    // The foot of the button, and the room kept under it.
    expect(scroller.scrollTop).toBe(460 + 12 - 400);
    scroller.remove();
  });
});

describe("a payment's row button", () => {
  const long = { modules: ['money', 'mail'] as ('money' | 'mail')[], action: 'File as Eating out' };

  it('keeps its full words where there is room', async () => {
    await renderApp(long);
    expect(
      waitingList()
        .getAllByRole('button', { name: /^File as Eating out:/ })[0]
        ?.textContent?.trim(),
    ).toBe('File as Eating out');
  });
});
