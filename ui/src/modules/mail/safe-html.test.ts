/** A mail's HTML, rebuilt before it is shown: what gets through, and what never does. */
import { describe, expect, it } from 'vitest';
import { HTML_MAX, pageSelector, safeMail } from './safe-html';

const PIXEL = 'data:image/png;base64,iVBORw0KGgo=';
/** As the engine sends it: what the mail says is inside the body, its styles with it. */
const shown = (html: string, loading = false) => {
  const { page, css } = safeMail(/<body/.test(html) ? html : `<body>${html}</body>`, loading);
  return { page, css, html: page.outerHTML, text: page.textContent ?? '' };
};
/** Every element and attribute in what was made. */
function everything(page: Element) {
  const all = [page, ...page.querySelectorAll('*')];
  return {
    tags: new Set(all.map((e) => e.localName)),
    attributes: all.flatMap((e) => [...e.attributes].map((a) => [a.name, a.value] as const)),
  };
}

describe('a hostile mail', () => {
  it('keeps no script, handler or script address', () => {
    const { page, text } = shown(`
      <p onclick="steal()">Hi<script>steal()</script></p>
      <img src="x" onerror="steal()">
      <a href="javascript:steal()">one</a>
      <a href="  JaVaScRiPt:steal()">two</a>
      <a href="data:text/html,<script>steal()</script>">three</a>
      <a href="vbscript:steal">four</a>
      <a href="/relative">five</a>
      <a href="https://example.com/ok">six</a>
      <a href="mailto:a@example.com">seven</a>`);
    const { tags, attributes } = everything(page);
    expect(tags.has('script')).toBe(false);
    expect(attributes.filter(([name]) => name.startsWith('on'))).toEqual([]);
    expect(attributes.filter(([name]) => name === 'href').map(([, v]) => v)).toEqual([
      'https://example.com/ok',
      'mailto:a@example.com',
    ]);
    expect(text).not.toContain('steal');
  });

  it('drops frames, forms, page tags, svg and math, keeping plain words', () => {
    const { page, text } = shown(`
      <iframe srcdoc="<script>a()</script>"></iframe><object data="x"></object><embed src="x">
      <meta http-equiv="refresh" content="0;url=https://example.com"><base href="https://example.com/">
      <link rel="stylesheet" href="https://example.com/a.css">
      <form action="https://example.com"><input name="p" type="password"><button>Send</button>
        <select><option>pick</option></select><textarea>typed</textarea>Fill this in</form>
      <svg><script>a()</script><a href="https://example.com">s</a></svg><math><mi>m</mi></math>
      <template><img src="x" onerror="a()"></template><unknown-thing id="x" name="y">kept words</unknown-thing>`);
    const { tags, attributes } = everything(page);
    for (const tag of ['iframe', 'object', 'embed', 'meta', 'base', 'link', 'form', 'input'])
      expect(tags.has(tag)).toBe(false);
    for (const tag of ['button', 'select', 'textarea', 'svg', 'math', 'template'])
      expect(tags.has(tag)).toBe(false);
    expect(attributes.map(([name]) => name)).not.toContain('id');
    expect(attributes.map(([name]) => name)).not.toContain('name');
    expect(attributes.map(([name]) => name)).not.toContain('srcdoc');
    expect(text).toContain('Fill this in');
    expect(text).toContain('kept words');
    expect(text).not.toContain('typed');
  });

  it.each([
    '<math><mtext><table><mglyph><style><img src=x onerror=a()></style></mglyph></table></mtext></math>',
    '<svg><style><img src=x onerror=a()></style></svg>',
    '<noscript><p title="</noscript><img src=x onerror=a()>">',
    '<style><style/><img src=x onerror=a()></style>',
    '<scr<script>ipt>a()</script>',
    '<<img src=x onerror=a()//<',
    '<div><table><div></table><img/src/onerror=a()></div>',
    '<!--><img src=x onerror=a()>-->',
  ])('survives %s', (html) => {
    const { page } = shown(html);
    const { tags, attributes } = everything(page);
    expect(tags.has('script')).toBe(false);
    expect(attributes.filter(([name]) => name.startsWith('on'))).toEqual([]);
    expect(attributes.filter(([name]) => name === 'src')).toEqual([]);
  });

  it('asks for nothing through its styles', () => {
    const { page, css } = shown(`<style>
        @import url(https://example.com/a.css);
        @font-face { font-family: a; src: url(https://example.com/a.woff) }
        p { background: url(https://example.com/a.png); color: red }
        div { background-image: u\\72l("https://example.com/b.png") }
        i { list-style-image: image-set("https://example.com/c.png" 1x) }
        @media (max-width: 600px) { b { background: url('https://example.com/d.png') } }
        em { --later: url(https://example.com/e.png) }
      </style>
      <p style="background:url(https://example.com/f.png);color:blue">words</p>
      <table background="https://example.com/g.png"><tr><td>cell</td></tr></table>
      <img src="https://example.com/h.png" srcset="https://example.com/i.png 2x">`);
    expect(css).not.toContain('example.com');
    expect(css).not.toContain('@import');
    expect(css).toContain('color:red');
    expect(page.outerHTML).not.toContain('example.com');
    expect(page.querySelector('p')!.style.color).toBe('blue');
  });

  it('cannot draw over the app or reach the host', () => {
    const { page, css } = shown(`<style>
        :host { display: none } ::slotted(*) { color: red } p::part(x) { color: red }
        .cover { position: fixed; inset: 0 } .stick { position: sticky; top: 0; color: red }
        .v { position: var(--p) }
      </style><div style="position:fixed;top:0;color:green">x</div>`);
    expect(css).toContain('color:red');
    expect(css).not.toContain(':host');
    expect(css).not.toContain('slotted');
    expect(css).not.toContain('part(');
    expect(css).not.toContain('position');
    expect(page.querySelector('div')!.style.position).toBe('');
  });

  // jsdom's parser takes seconds over this nesting on a busy machine; browsers do not.
  it('reads a very deep mail without failing', { timeout: 20_000 }, () => {
    expect(shown(`${'<div>'.repeat(5000)}deep`).html.length).toBeLessThan(20_000);
  });

  it('reads a very long mail without failing', () => {
    expect(shown(`<p>${'a '.repeat(200_000)}</p>end`).text).toContain('end');
  });

  // The time is jsdom's own parsing of the string, which no browser shares, and not safeMail's.
  it('reads no more than its limit of the longest string', { timeout: 20_000 }, () => {
    const long = shown('x'.repeat(HTML_MAX + 10)).text.replaceAll('\u200b', '');
    expect(long.length).toBeLessThanOrEqual(HTML_MAX);
  });
});

describe('a mail as it was made', () => {
  it('shows what comes after a large image', () => {
    const big = `data:image/png;base64,${'A'.repeat(1_200_000)}`;
    const { page, text } = shown(`<body><img src="${big}"><p>After the picture</p></body>`);
    expect(text).toContain('After the picture');
    expect(page.querySelector('img')!.getAttribute('src')).toBe(big);
  });

  it('keeps its rules for the page, for the elements standing in for it', () => {
    const { page, css } = shown(
      `<html data-dm="native"><head><style>p{color:red}</style></head>
       <body style="color: navy"><style>body, html > .a, :root b { margin: 0 } .body { margin: 1px }</style></body></html>`,
    );
    expect(page.getAttribute('data-dm')).toBe('native');
    expect(page.querySelector('mail-body')!.getAttribute('style')).toContain('navy');
    expect(css).toContain('mail-body, mail-html > .a, :is(mail-html, .-none-) b');
    expect(css).toContain('.body{');
    // The head's styles are the engine's frame.
    expect(css).not.toContain('red');
  });

  it('rewrites only element names', () => {
    expect(pageSelector('[data-x="body"] .html #body body.a')).toBe(
      '[data-x="body"] .html #body mail-body.a',
    );
  });

  it('holds the room of an image still on its way, and never shows a broken one', () => {
    const html = `<img data-blocked-src="https://example.com/a.png" width="120" height="40" alt="Logo">
      <img data-blocked-src="https://example.com/dot.gif" width="1" height="1" alt="dot">
      <img src="cid:photo" alt="Photo"><img src="cid:none">`;
    const waiting = shown(html, true);
    expect(waiting.page.querySelector('img')).toBeNull();
    const box = waiting.page.querySelector<HTMLElement>('mail-missing')!;
    expect([box.style.width, box.style.height, box.textContent]).toEqual(['120px', '40px', '']);
    expect(waiting.text).not.toContain('dot');

    const after = shown(html);
    expect(after.page.querySelector('img')).toBeNull();
    expect([...after.page.querySelectorAll('mail-missing')].map((m) => m.textContent)).toEqual([
      'Logo',
      'Photo',
    ]);
  });

  it('keeps an image that is in the document', () => {
    expect(shown(`<img src="${PIXEL}" alt="a">`).page.querySelector('img')).not.toBeNull();
    expect(
      shown('<img src="data:image/svg+xml;base64,PHN2Zz4=">').page.querySelector('img'),
    ).toBeNull();
  });
});
