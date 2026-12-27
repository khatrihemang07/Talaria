/** Focus rings are for keys: a finger that gets the focus back sees none. */
import { fireEvent } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import { renderApp } from '../test/render';

describe('after a finger', () => {
  it('marks the page so that no ring is drawn, until a key is used', async () => {
    await renderApp();
    const touched = () => document.documentElement.dataset.touched;
    fireEvent.touchStart(document.querySelector('#app')!);
    expect(touched()).toBe('yes');
    fireEvent.keyDown(window, { key: 'Tab' });
    expect(touched()).toBeUndefined();
  });
});
