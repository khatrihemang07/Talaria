/** Rules of the style sheets that a page without layout cannot show. */
/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import jobBody from '../../modules/apply/JobBody.svelte?raw';

// Vitest hands an imported style sheet over empty, so these are read from disk.
const sheet = (name: string) => readFileSync(`src/lib/design/${name}.css`, 'utf8');
const controls = sheet('controls');
const mail = sheet('mail');
const overlays = sheet('overlays');
const responsive = sheet('responsive');

/** The z-index a rule of the sheet gives to exactly this selector. */
const layer = (css: string, selector: string) =>
  Number(css.match(new RegExp(`\\n\\${selector} \\{[^}]*?z-index: (\\d+)`))?.[1]);

describe('the style sheets', () => {
  it('give the block that says where a job stands no class that Mail lays out', () => {
    const name = jobBody.match(/<section class="([\w-]+)" aria-label="Where it stands"/)?.[1];
    expect(name).toBeDefined();
    expect(mail).not.toMatch(new RegExp(`\\.${name}(?![\\w-])`));
  });

  it('ring a chosen chip, whether it is pressed or checked', () => {
    for (const css of [controls, responsive]) {
      expect(css).toMatch(/\.chip\[aria-checked="true"\][^{]*\{[^}]*var\(--accent\)/);
    }
  });

  // At one level the order in the page decides, so a confirmation's scrim covers Settings.
  it('stack a scrim no lower than the dialog it may open over', () => {
    expect(layer(overlays, '.scrim')).toBeGreaterThanOrEqual(layer(overlays, '.dialog'));
  });
});
