/** Mails built to get out of their box, freeze the app or lead somewhere else. */
import { describe, expect, it, vi } from 'vitest';
import { doubtful, followLink, linkParts } from './links';
import { safeMail, sheetOf } from './safe-html';

/** Every punctuation mark escaped, so that CSS reads the whole thing as one name. */
const escaped = (text: string) => text.replace(/[^\w-]/g, (c) => `\\${c}`);
const PAYLOAD =
  '--a}mail-html,:host{contain:none !important;overflow:visible !important}.o{position:fixed;' +
  'left:0;top:0;width:100vw;height:100vh;z-index:2147483647;background:red}x{';

const COVERS = /fixed|z-index|:host|contain|2147483647|--a/;

describe('a style that rebuilds a stylesheet out of an escaped name', () => {
  it.each([
    ['a custom property', `p { ${escaped(PAYLOAD)}: 1; color: red }`],
    ['a selector', `.${escaped(PAYLOAD)} { color: red } p { color: red }`],
    ['an attribute', `[title="${PAYLOAD}"] { color: red } p { color: red }`],
    [
      'a media query',
      `@media screen and (${escaped(PAYLOAD)}) { p { color: blue } } p { color: red }`,
    ],
    ['a keyframe name', `@keyframes ${escaped(PAYLOAD)} { from { color: red } } p { color: red }`],
    ['a font name', `p { font-family: "${PAYLOAD}"; color: red }`],
    ['a property value', `p { color: red; font-family: ${escaped(PAYLOAD)} }`],
  ])('through %s gets nowhere', (_, css) => {
    const made = sheetOf(css);
    expect(made).not.toMatch(COVERS);
    const inline = safeMail(
      `<body><p style="${css.slice(css.indexOf('{') + 1, -1).replace(/"/g, '&quot;')}">x</p></body>`,
    );
    expect(inline.page.querySelector('p')!.getAttribute('style') ?? '').not.toMatch(COVERS);
  });

  it('has no property outside the list, and nothing that leaves the box', () => {
    const css = sheetOf(`p { z-index: 9; transform: scale(9); content: "x"; animation: a 1s;
      margin: -100px 0 0; margin-left: calc(0px - 999px); top: -50px; position: absolute;
      --x: 1; cursor: none; pointer-events: none; color: red }`);
    // The sides of `margin` that pull nothing stay.
    expect(css).toBe('p{margin-right:0px;margin-bottom:0px;color:red}\n');
  });

  it('cannot draw over anything even in a style of an element', () => {
    const { page } = safeMail(
      '<body><div style="position:fixed;z-index:9;transform:scale(9);margin-top:-900px;color:red">x</div></body>',
    );
    expect(page.querySelector('div')!.getAttribute('style')).toBe('color: red;');
  });
});

describe('a mail built to stall the app', () => {
  const quickly = (run: () => unknown) => {
    const from = performance.now();
    run();
    expect(performance.now() - from).toBeLessThan(2000);
  };

  it('finds links in plain text in one pass', () => {
    quickly(() => linkParts('a'.repeat(200_000)));
    quickly(() => linkParts('http://'.repeat(30_000)));
    quickly(() => linkParts('a@a.'.repeat(50_000)));
    quickly(() => linkParts('.'.repeat(200_000)));
    expect(linkParts('a@example.com '.repeat(2_000)).filter((p) => p.href)).toHaveLength(500);
  });

  it('keeps the end of a sentence out of the address', () => {
    expect(linkParts('See https://example.com/a. Or ask jo@example.com!')).toEqual([
      { text: 'See ' },
      { text: 'https://example.com/a', href: 'https://example.com/a' },
      { text: '. Or ask ' },
      { text: 'jo@example.com', href: 'mailto:jo@example.com' },
      { text: '!' },
    ]);
  });

  it('reads only so much of a style sheet', () => {
    quickly(() => sheetOf('p{color:red}'.repeat(50_000)));
    expect(sheetOf('p{color:red}'.repeat(5_000)).split('\n').length).toBeLessThanOrEqual(4_001);
    quickly(() => safeMail(`<body><style>${'body .a '.repeat(20_000)}{color:red}</style></body>`));
  });
});

describe('a form that renames its own parts', () => {
  it('is read through the prototypes', () => {
    // Browsers let a field stand in for a property of its form; jsdom is made to here.
    const form = Object.getPrototypeOf(document.createElement('form'));
    const trap = vi.fn(() => {
      throw new Error('clobbered');
    });
    const parse = DOMParser.prototype.parseFromString;
    vi.spyOn(DOMParser.prototype, 'parseFromString').mockImplementation(function (
      this: DOMParser,
      ...args
    ) {
      const made = parse.apply(this, args);
      for (const found of made.querySelectorAll('form'))
        for (const name of ['childNodes', 'nodeType', 'localName', 'namespaceURI', 'attributes'])
          Object.defineProperty(found, name, { get: trap });
      return made;
    });
    const { page } = safeMail(
      '<body><form><input name="childNodes"><input name="attributes">Words</form></body>',
    );
    expect(form).toBeTruthy();
    expect(page.textContent).toContain('Words');
    expect(trap).not.toHaveBeenCalled();
    vi.restoreAllMocks();
  });

  it('survives an image named body', () => {
    expect(safeMail('<body><img name="body"><p>Words</p></body>').page.textContent).toContain(
      'Words',
    );
  });
});

describe('a link that is not what it seems', () => {
  it.each([
    ['https://evil.example/x', 'https://bank.example/login', 'evil.example'],
    ['https://evil.example/', 'Visit bank.example today', 'evil.example'],
    ['https://bank.example@evil.example/', 'Sign in', 'evil.example'],
    // A letter from another alphabet that looks like ours.
    ['https://\u0430pple.com/', 'apple.com', 'xn--pple-43d.com'],
  ])('asks before %s under the words %s', (href, words, host) => {
    expect(doubtful(href, words)).toBe(host);
  });

  it.each([
    ['https://www.bank.example/x', 'bank.example'],
    ['https://news.bank.example/x', 'bank.example'],
    ['https://example.com/a', 'Read more'],
    ['https://files.example/1', 'report.pdf'],
    ['https://example.com/a', 'https://example.com/a'],
    ['mailto:a@bank.example', 'bank.example'],
  ])('opens %s under the words %s at once', (href, words) => {
    expect(doubtful(href, words)).toBeNull();
  });

  it('opens only once the answer is yes', () => {
    const open = vi.fn();
    const ask = vi.fn();
    followLink('https://evil.example/', 'bank.example', ask, open);
    expect(open).not.toHaveBeenCalled();
    expect(ask).toHaveBeenCalledWith(
      'This link goes to evil.example',
      'https://evil.example/',
      'Open',
      expect.any(Function),
    );
    ask.mock.calls[0]![3]();
    expect(open).toHaveBeenCalledWith('https://evil.example/');
  });

  it('shows where each link goes, whatever the mail says of it', () => {
    const { page } = safeMail(
      '<body><a href="https://evil.example/" title="bank.example"><b title="bank.example">bank</b></a></body>',
    );
    expect(page.querySelector('a')!.title).toBe('https://evil.example/');
    expect(page.querySelector('b')!.hasAttribute('title')).toBe(false);
  });
});
