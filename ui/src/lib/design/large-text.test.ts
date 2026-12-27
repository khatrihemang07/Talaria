/** Rules of the style sheets that a phone showed are needed, which a page without layout cannot. */
/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

const sheet = (name: string) =>
  readFileSync(`src/lib/design/${name}.css`, 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
const money = sheet('money');
const lists = sheet('lists');
/** Every rule as its selector and body, those inside an at-rule included. */
const rules = (css: string) =>
  [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)].map((m) => ({ on: m[1]!.trim(), body: m[2]! }));

describe('what Android draws larger', () => {
  it('is met by a flag from the measured zoom, not by em queries it does not move', () => {
    expect(money).not.toMatch(/@container[^{]*\(max-width: \d+em\)/);
    expect(money).toContain(':root[data-large]');
  });

  it('never hides what overflows a figure', () => {
    const figures = /\.tx-(figure|dfig|amt)\b|\.tx-tile3 b|\.minis b\b|\.tx-cat \.ca\b|\.ma b/;
    for (const rule of [...rules(money), ...rules(lists)])
      if (figures.test(rule.on)) expect(rule.body, rule.on).not.toMatch(/overflow: hidden/);
  });

  it('lets a tile put its columns under a figure that needs the width', () => {
    const tile = rules(money).find((r) => r.on === '.tx-tile3')!;
    expect(tile.body).toContain('flex-wrap: wrap');
  });

  it('lets Home’s small cards take a line of their own', () => {
    const row = rules(lists).find((r) => r.on === '.minis')!;
    expect(row.body).toContain('flex-wrap: wrap');
    const card = rules(lists).find((r) => r.on === '.minis button')!;
    expect(card.body).not.toMatch(/min-width: 0|container-type/);
  });

  it('keeps the end of a menu clear of the navigation bar', () => {
    for (const rule of rules(money))
      if (/\.dialog\.menu/.test(rule.on) && /padding(-bottom)?:/.test(rule.body))
        expect(rule.body, rule.on).toContain('var(--safe-bottom');
    expect(money).not.toContain('env(safe-area-inset-bottom)');
  });

  it('styles the label of a small card, not the figure’s own span', () => {
    for (const css of [lists, sheet('platform')])
      expect(rules(css).some((r) => r.on === '.minis span')).toBe(false);
  });
});
