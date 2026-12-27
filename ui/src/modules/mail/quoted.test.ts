/** A plain mail keeps its lines, and what it quotes is folded. */
/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { screen, within } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import { fakeEngine } from '../../test/fake-engine';
import { mailMessage, mailThread, person } from '../../test/fake-mail';
import { mailRow, places, renderApp } from '../../test/render';
import { quotedParts } from './quoted';

const REPLY =
  'Hi Sam,\nTuesday works.\n\nPriya\n\nOn Friday Daniel wrote:\n> I can join\n> any afternoon.';

describe('quoted text', () => {
  it('parts what was said from what was quoted, losing nothing', () => {
    const parts = quotedParts(REPLY);
    expect(parts.map((p) => p.quoted)).toEqual([false, true]);
    expect(parts.map((p) => p.text).join('\n')).toBe(REPLY);
  });
  it('leaves answers written between quoted lines in sight', () => {
    const parts = quotedParts('> Coffee?\nYes.\n> Tea?\nNo.');
    expect(parts.filter((p) => !p.quoted).map((p) => p.text)).toEqual(['Yes.', 'No.']);
  });
  it('folds an earlier mail without marks, and a wrapped attribution', () => {
    const parts = quotedParts('See below.\nOn Friday, 25 December,\nDaniel wrote:\nOld words.');
    expect(parts.map((p) => p.quoted)).toEqual([false, true]);
  });
  it('folds nothing where nothing would be left', () => {
    expect(quotedParts('> only this')).toEqual([{ text: '> only this', quoted: false }]);
  });

  it('is behind a button, and the lines of the rest stand as written', async () => {
    const thread = mailThread('m1', 'Priya Raman', 'Tuesday?');
    thread.messages = [mailMessage({ id: 'a', from: person('Priya Raman'), text: REPLY })];
    const engine = fakeEngine({ modules: ['mail'], mail: { threads: [thread] } });
    const app = await renderApp({}, 1440, engine);
    await app.user.click(within(places()).getByRole('button', { name: /^Mail/ }));
    await app.user.click(mailRow(/Tuesday\?/));
    const open = screen.getByRole('region', { name: 'Open mail' });
    const more = await within(open).findByRole('button', { name: 'Show quoted text' });
    const plain = open.querySelector('.thread .plain')!;
    expect(plain.textContent).toContain('Hi Sam,\nTuesday works.\n\nPriya');
    expect(plain.textContent).not.toContain('any afternoon');
    await app.user.click(more);
    expect(plain.textContent).toContain('> I can join\n> any afternoon.');
  });

  // A test cannot lay the page out, so the rule that keeps the lines is read from its sheet.
  it('is drawn with its line breaks kept, wherever the mail is shown', () => {
    const css = readFileSync('src/lib/design/mail.css', 'utf8');
    expect(css).toMatch(/\n\.thread \.plain \{\s*white-space: pre-wrap;/);
  });
});
