/** A phone on its side is still a phone; a tablet, an iPad and a small window are what they were. */
import { screen } from '@testing-library/svelte';
import { afterEach, describe, expect, it } from 'vitest';
import { dialog, mailInDialog, places, renderApp as renderReal, waitingList } from '../test/render';
import { isHandheld } from './layout.svelte';

/** The screen itself, in CSS pixels, and whether a finger is its pointer. */
function device(width: number, height: number, touch: boolean) {
  Object.defineProperty(window, 'screen', { configurable: true, value: { width, height } });
  window.matchMedia = ((query: string) => ({
    matches: touch && query === '(pointer: coarse)',
    addEventListener() {},
    removeEventListener() {},
  })) as unknown as typeof window.matchMedia;
}
const before = { screen: window.screen, matchMedia: window.matchMedia };
afterEach(() => {
  Object.defineProperty(window, 'screen', { configurable: true, value: before.screen });
  window.matchMedia = before.matchMedia;
  window.innerWidth = 1024;
});

const tick = () => new Promise((r) => setTimeout(r, 0));
const resize = async (width: number) => {
  window.innerWidth = width;
  window.dispatchEvent(new Event('resize'));
  await tick();
};
const open = (width: number) => renderReal({}, width, undefined, mailInDialog);
const body = () => document.body.classList;

describe('which device is a phone', () => {
  it.each([
    ['a phone held upright', 390, 844, true, true],
    ['the same phone on its side', 870, 392, true, true],
    ['a small phone', 780, 360, true, true],
    ['a small tablet', 600, 960, true, false],
    ['an iPad', 744, 1133, true, false],
    ['a small window of a Mac', 870, 392, false, false],
    ['a screen that does not say its size', 0, 0, true, false],
  ])('%s', (_name, width, height, touch, phone) => {
    device(width, height, touch);
    expect(isHandheld(window)).toBe(phone);
  });
});

describe('a phone on its side', () => {
  it('has the phone’s places and no sidebar', async () => {
    device(870, 392, true);
    await open(870);
    expect(body().contains('is-phone')).toBe(true);
    expect(body().contains('is-side')).toBe(true);
    expect(document.getElementById('side')).toBeNull();
    expect(document.getElementById('tabs')).toBeTruthy();
    expect(places().id).toBe('tabs');
  });

  it('keeps what is open and typed while it is turned', async () => {
    device(390, 844, true);
    const { user } = await open(390);
    expect(body().contains('is-side')).toBe(false);
    await user.click(waitingList().getByRole('button', { name: /^Reply to Ada Vale/ }));
    await user.click(screen.getByRole('button', { name: 'Reply' }));
    await user.type(screen.getByRole('textbox', { name: 'Your reply' }), 'Friday');
    for (const width of [844, 390]) {
      await resize(width);
      const box = screen.getByRole('textbox', { name: 'Your reply' }) as HTMLTextAreaElement;
      expect(box.value).toBe('Friday');
      expect(document.activeElement).toBe(box);
      expect(dialog()).toBeTruthy();
      expect(body().contains('is-phone')).toBe(true);
      expect(body().contains('is-side')).toBe(width > 390);
    }
  });

  it('goes Back as a phone does, a settings page to the list', async () => {
    device(870, 392, true);
    const { user } = await open(870);
    await user.click(screen.getByRole('button', { name: 'More' }));
    await user.click(screen.getByRole('menuitem', { name: 'Settings' }));
    await user.click(screen.getByRole('button', { name: 'Appearance' }));
    window.talaria!.handleBack();
    await tick();
    expect(dialog('Settings')).toBeTruthy();
    window.talaria!.handleBack();
    await tick();
    expect(screen.queryByRole('dialog', { name: 'Settings' })).toBeNull();
  });
});

describe('what is not a phone', () => {
  it.each([
    ['a tablet', 1024, 768, true, 1024, 'is-tablet'],
    ['an iPad', 820, 1180, true, 820, 'is-tablet'],
    ['a small window of a Mac', 1440, 900, false, 870, 'is-tablet'],
  ])('%s keeps the sidebar', async (_name, sw, sh, touch, width, mode) => {
    device(sw, sh, touch);
    await open(width);
    expect(body().contains(mode)).toBe(true);
    expect(body().contains('is-phone')).toBe(false);
    expect(body().contains('is-side')).toBe(false);
    expect(document.getElementById('side')).toBeTruthy();
  });
});
