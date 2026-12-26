import { screen, waitFor } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import { renderApp } from '../test/render';
import { unfoldClip } from './unfold';

/** What Tauri's own drag script decides, for a press on `el`: see tauri/src/window/scripts/drag.js. */
function dragsWindow(el: Element | null): boolean {
  for (let at = el; at; at = at.parentElement) {
    const region = at.getAttribute('data-tauri-drag-region');
    const control = at.matches(
      'a, button, input, select, textarea, label, [tabindex]:not([tabindex="-1"])',
    );
    if (control && region === null) return false;
    if (region === 'deep') return true;
    if (region !== null) return region !== 'false' && at === el;
  }
  return false;
}

describe('dragging the window', () => {
  it('works from every empty part of the header and sidebar, and from the title', async () => {
    await renderApp();
    for (const where of [
      '.band',
      '.head',
      '.head h1',
      '.head .tools',
      '#side',
      '#nav',
      '.foot',
      '.stop',
    ]) {
      expect(document.querySelector(where), where).not.toBeNull();
      expect(dragsWindow(document.querySelector(where)), where).toBe(true);
    }
  });

  it('never starts on a control or in the content', async () => {
    await renderApp();
    for (const where of [
      '#collapse',
      '#nav button',
      '.foot .nav',
      '#edge',
      '.head .tools button',
      '#col',
    ]) {
      expect(document.querySelector(where), where).not.toBeNull();
      expect(dragsWindow(document.querySelector(where)), where).toBe(false);
    }
  });
});

describe('search', () => {
  it('is the size of its button to begin with, and all of the box at the end', () => {
    const button = { width: 78, height: 36 };
    const box = { width: 620, height: 540 };
    expect(unfoldClip(0, button, box)).toBe('inset(0.0px 0.0px 504.0px 542.0px round 8.0px)');
    expect(unfoldClip(1, button, box)).toBe(
      'inset(-104.0px -104.0px -104.0px -104.0px round 16.0px)',
    );
  });

  it('opens where its button is, and gives focus back to it', async () => {
    const { user } = await renderApp();
    const button = screen.getByRole('button', { name: 'Search and commands' });
    button.getBoundingClientRect = () => new DOMRect(1000, 20, 78, 36);
    await user.click(button);
    const box = screen.getByRole('dialog', { name: 'Command menu' });
    expect(box.style.top).toBe('20px');
    expect(box.style.right).toBe(`${window.innerWidth - 1078}px`);
    await user.keyboard('{Escape}');
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    expect(document.activeElement).toBe(button);
  });
});
