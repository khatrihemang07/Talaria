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
    const figures = /\.tx-(figure|dfig|amt)\b|\.minis b\b|\.tx-figures b|\.ma b/;
    for (const rule of [...rules(money), ...rules(lists)])
      if (figures.test(rule.on)) expect(rule.body, rule.on).not.toMatch(/overflow: hidden/);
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

  it('gives a payment’s name and category their whole words before it breaks one', () => {
    const list = rules(sheet('money-list'));
    const body = (on: string) =>
      list
        .filter((r) => r.on === on)
        .map((r) => r.body)
        .join('');
    expect(body('.tx-dtop .tx-name h3')).toContain('overflow-wrap: break-word');
    expect(body(':root[data-large] .tx-dtop .tx-dfig')).toContain('flex-basis: 100%');
    expect(body(':root[data-large] .tx-dtop .tx-pill')).toContain('white-space: normal');
  });

  it('takes the note of an account’s row and its amount off the name’s width', () => {
    // A page without layout cannot show what is squeezed, so the rules themselves are read.
    const narrow = sheet('money-accounts').split('@container groups (max-width: 480px)')[1]!;
    const own = rules(narrow.split('/* the page of')[0]!.split('@container')[0]!);
    const body = (on: string) =>
      own
        .filter((r) => r.on === on)
        .map((r) => r.body)
        .join('');
    expect(body('.tx-brow')).toContain('flex-wrap: wrap');
    expect(body('.tx-brow .amt')).toContain('display: contents');
    expect(body('.tx-brow .amt small')).toContain('flex-basis: 100%');
    const all = rules(sheet('money-accounts'));
    const who = all
      .filter((r) => r.on === '.tx-brow .who')
      .map((r) => r.body)
      .join('');
    expect(who).toContain('overflow-wrap: break-word');
    expect(who).not.toContain('anywhere');
  });

  const shell = ['overlays', 'companion', 'platform', 'responsive'].map(sheet).join('');

  it('wraps a dialog’s header, so that Close is never pushed off', () => {
    const header = rules(sheet('overlays')).find((r) => r.on === '.mh')!;
    expect(header.body).toContain('flex-wrap: wrap');
  });

  it('puts an activity row’s date above its words', () => {
    const date = rules(shell).find((r) => r.on === ':root[data-large] .activity .meta')!;
    expect(date.body).toContain('order: -1');
  });

  it('grows a face with its initials', () => {
    for (const size of ['', '.s', '.l', '.xl']) {
      const face = rules(money).find((r) => r.on === `.tx-face${size}`)!;
      expect(face.body, size).toContain('var(--zoom');
    }
  });

  // fit.ts measures against this box, so its width must not come from the figure.
  it('gives the amount in a detail the whole width to be measured against', () => {
    const amount = rules(money).find((r) => r.on === '.tx-dfig')!;
    expect(amount.body).toContain('align-self: stretch');
  });
});
