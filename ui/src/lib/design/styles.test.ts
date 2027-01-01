/** Rules of the style sheets that a page without layout cannot show. */
/// <reference types="node" />
import { readdirSync, readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import standing from '../../modules/apply/Standing.svelte?raw';
import { TEXT_SIZES } from '../../shell/fit';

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
    const name = standing.match(/<section class="([\w-]+)" aria-label="Where it stands"/)?.[1];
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

  it('scale every font size by the chosen text size, never under 12px', () => {
    const sized =
      /^(var\(--fs2?\)|inherit|max\((12px|var\(--(field|chrome)-min, \d+px\)), calc\(.*var\(--(ts|chrome-scale)(, 1)?\)\)\))$/;
    const names = readdirSync('src/lib/design').filter((n) => n.endsWith('.css'));
    const declared = names.flatMap((name) =>
      [
        ...readFileSync(`src/lib/design/${name}`, 'utf8').matchAll(
          /(?<![\w-])(font-size|--fs2?): ([^;]+);/g,
        ),
      ].map((m) => ({ name, property: m[1], value: m[2]!.replace(/\s+/g, ' ') })),
    );
    expect(declared.length).toBeGreaterThan(80);
    expect(declared.filter((d) => !sized.test(d.value))).toEqual([]);
  });

  it('draw the sizes the interface measures by', () => {
    const tokens = sheet('tokens');
    for (const [size, scale] of Object.entries(TEXT_SIZES)) {
      const selector = size === 'standard' ? ':root' : `:root\\[data-text="${size}"\\]`;
      expect(tokens).toMatch(new RegExp(`${selector} \\{[^}]*--ts: ${scale};`));
    }
  });

  // Measured in em, so the columns give way as the words grow.
  it("lay a figure's legend in one column when two no longer fit", () => {
    expect(sheet('lists')).toMatch(
      /\n\.legend \{[^}]*grid-template-columns: repeat\(auto-fill, minmax\([^;]*[\d.]+em[^}]*font-size:/,
    );
    expect(sheet('lists')).toMatch(/\n\.legend div \{[^}]*flex-wrap: wrap/);
  });

  it('lay four choices out two by two where one row cannot hold them', () => {
    expect(responsive).toMatch(
      /@container \(max-width: \d+em\) \{[^@]*\.seg\.pairs \{[^}]*grid-template-columns: repeat\(2,/,
    );
  });

  it('wrap names in Transactions where words are large or the window is a phone', () => {
    const money = sheet('money');
    for (const where of ['data-text="large"', 'data-text="extra_large"', 'body.is-phone']) {
      expect(money).toMatch(new RegExp(`${where}\\]? \\.tx-cut[^{}]*\\{[^}]*white-space: normal`));
    }
  });

  it('put the button of every waiting statement in the same place on a phone', () => {
    expect(sheet('money')).toMatch(
      /body\.is-phone \.tx-stops \.tx-note > \.grow \{[^}]*flex: 1 1 calc\(100% - 48px\)/,
    );
  });
});

// What a phone does with these cannot be laid out here.
describe('the style sheets on a phone', () => {
  const platform = sheet('platform');
  const apply = sheet('apply');

  it('let a module menu take the whole width of its sheet', () => {
    expect(responsive).toMatch(/body\.is-phone \.menu\.pop \{\s*width: auto;\s*max-width: none;/);
  });

  it('keep a whole sheet, footer or none, above the navigation buttons', () => {
    expect(platform).toMatch(/body\.is-phone \.modal \{[^}]*padding-bottom: var\(--safe-bottom\)/);
  });

  it('give the bars’ room to what is typed while the keyboard is up', () => {
    expect(platform).toMatch(
      /\[data-keyboard\][^{]*#tabs, \.fabslot, \.modulebars[^{]*\{\s*display: none/,
    );
    expect(platform).toMatch(
      /\[data-keyboard\][^{]*:has\(\.compose:focus-within[^{]*\)\s+\.mf \{\s*display: none/,
    );
  });

  it('keep who a bill is from whole beside a long amount, at every width', () => {
    expect(mail).toMatch(/\n\.fmail \.f-row\.due \.f-hit \{\s*flex-wrap: wrap/);
    expect(mail).toMatch(/\n\.fmail \.f-row\.due \.f-two \.f-head \{\s*white-space: normal/);
  });

  it('break a title between words, however large', () => {
    expect(apply).toMatch(/\.head\.tooled h1 \{[^}]*min-width: min-content/);
    expect(responsive).toMatch(/\.head h1 \{[^}]*overflow-wrap: break-word/);
  });

  it('scroll the week sideways once seven days do not fit', () => {
    expect(apply).toMatch(/\nbody\.is-phone \.days \{[^}]*overflow-x: auto/);
  });

  it('draw no ring round a card after a finger', () => {
    expect(sheet('base')).toMatch(
      /\[data-touched\] :is\(\.tr, \.mrow\):has\(\.jmain:focus-visible\)/,
    );
  });

  it('keep every sheet between the buttons at a phone’s side', () => {
    expect(mail).toMatch(
      /\.dialog\.drawer \{[^}]*width: calc\(min\(312px, 84%\) \+ var\(--safe-left\)\);[^}]*var\(--safe-bottom\)\s+var\(--safe-left\);/,
    );
    expect(sheet('money')).toMatch(
      /body\.is-phone \.dialog\.menu:has\(\.tx-picker, \.tx-choices\) \{[^}]*padding-left: calc\(10px \+ var\(--safe-left\)\);\s*padding-right: calc\(10px \+ var\(--safe-right\)\)/,
    );
    expect(apply).toMatch(
      /\.dialog\.modal\.wide \{\s*width: min\([^;]*var\(--safe-left\) - var\(--safe-right\)/,
    );
  });

  // `.sh`, a heading's, indented every payee to sort by 44px past its chips.
  it('give the categories’ own parts no class another sheet lays out on its own', () => {
    const own = [...sheet('money-categories').matchAll(/\.([a-z][\w-]*)/g)].map((m) => m[1]!);
    const shared = [
      'btn',
      'dialog',
      'field',
      'grow',
      'ibtn',
      'link',
      'menu',
      'modal',
      'nav',
      'off',
      'seg',
    ];
    const names = [...new Set(own)].filter((n) => !n.startsWith('tx-') && !shared.includes(n));
    const others = readdirSync('src/lib/design')
      .filter((n) => n.endsWith('.css') && n !== 'money-categories.css')
      .map((n) => readFileSync(`src/lib/design/${n}`, 'utf8').replace(/\/\*[\s\S]*?\*\//g, ''))
      .join('\n');
    const alone = (n: string) => new RegExp(`(^|[},]\\s*)\\.${n}(?![\\w-])[^,{]*[,{]`, 'm');
    expect(names.filter((n) => alone(n).test(others))).toEqual([]);
  });
});
