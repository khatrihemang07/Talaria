/**
 * A mail's HTML rebuilt from an allowlist, to be shown in a shadow root. The engine has already made
 * it safe; this is the wall that does not rely on that. The mail is parsed into a document that
 * loads and runs nothing, and only what is listed here is made again, node by node. Nothing is ever
 * written back as HTML.
 */

/**
 * The most characters read. The engine cuts a mail at 400,000 and then puts its images in as
 * `data:` addresses, up to 8 MB of them, so the document that arrives is far longer.
 */
export const HTML_MAX = 16_000_000;
/** Deeper than this is not a mail. */
const DEPTH = 200;
const XHTML = 'http://www.w3.org/1999/xhtml';

const words = (list: string) => new Set(list.split(' '));

const KEEP = words(
  'a abbr acronym address article aside b bdi bdo big blockquote br caption center cite code col ' +
    'colgroup dd del details dfn div dl dt em figcaption figure font footer h1 h2 h3 h4 h5 h6 ' +
    'header hr i img ins kbd li main mark nav ol p picture pre q s samp section small span strike ' +
    'strong sub summary sup table tbody td tfoot th thead time tr tt u ul var wbr',
);
/** Gone with everything in them. Anything else unknown leaves its words behind. */
const DROP = words(
  'applet audio base button canvas datalist embed frame frameset head iframe input link math meta ' +
    'noembed noframes noscript object optgroup option plaintext portal script select slot source ' +
    'style svg template textarea title track video xmp',
);
const ATTRIBUTES = words(
  'align alt aria-hidden bgcolor border cellpadding cellspacing class color colspan dir face height ' +
    'hidden lang nowrap rowspan size span start title valign width',
);
const DATA_IMAGE = /^data:image\/(png|jpeg|gif|webp)[;,]/i;
const LINKS = new Set(['http:', 'https:', 'mailto:']);

/* ---------- styles ---------- */

const unescaped = (css: string) =>
  css.replace(/\\([0-9a-f]{1,6})[ \t\n]?|\\([\s\S])/gi, (_, hex: string, one: string) =>
    hex ? String.fromCodePoint(Math.min(Number.parseInt(hex, 16) || 0xfffd, 0x10ffff)) : one,
  );
const OWN_IMAGE = /url\(\s*(["']?)data:image\/(?:png|jpeg|gif|webp);[a-z0-9+/=;,]*\1\s*\)/gi;
/** Everything that can make CSS ask for something. */
const FETCHES =
  /url\s*\(|image-set\s*\(|image\s*\(|src\s*\(|cross-fade\s*\(|element\s*\(|paint\s*\(|expression\s*\(|@import/i;

function allowed(property: string, value: string): boolean {
  const name = unescaped(property).toLowerCase();
  if (name === 'behavior' || name === '-moz-binding') return false;
  const plain = unescaped(value);
  if (FETCHES.test(plain.replace(OWN_IMAGE, ''))) return false;
  if (name === 'position') return /^\s*(static|relative|absolute)\s*$/i.test(plain);
  return true;
}

function declarations(style: CSSStyleDeclaration): [string, string, string][] {
  const out: [string, string, string][] = [];
  for (let i = 0; i < style.length; i++) {
    const name = style[i]!;
    const value = style.getPropertyValue(name);
    if (value && allowed(name, value)) out.push([name, value, style.getPropertyPriority(name)]);
  }
  return out;
}

const WORD = /^(?:[-\w]|[^\p{ASCII}]|\\[\s\S])+/u;
const BEFORE_TYPE = /(^|[\s,(>+~|])$/;

/**
 * A selector of the mail's page, for the two elements standing in for its `html` and `body`. Null
 * for one that reaches for the host or out of the shadow root.
 */
export function pageSelector(selector: string): string | null {
  let out = '';
  let brackets = 0;
  for (let i = 0; i < selector.length; ) {
    const c = selector[i]!;
    if (c === '"' || c === "'") {
      let end = i + 1;
      while (end < selector.length && selector[end] !== c) end += selector[end] === '\\' ? 2 : 1;
      out += selector.slice(i, end + 1);
      i = end + 1;
      continue;
    }
    if (c === '[') brackets++;
    if (c === ']') brackets--;
    if (c === ':' && !brackets) {
      const colons = selector[i + 1] === ':' ? '::' : ':';
      const name = WORD.exec(selector.slice(i + colons.length))?.[0] ?? '';
      const lower = unescaped(name).toLowerCase();
      if (lower === 'host' || lower === 'host-context' || lower === 'slotted' || lower === 'part')
        return null;
      out += lower === 'root' ? ':is(mail-html, .-none-)' : colons + name;
      i += colons.length + name.length;
      continue;
    }
    const word = WORD.exec(selector.slice(i))?.[0];
    if (word) {
      const lower = word.toLowerCase();
      const type = !brackets && (lower === 'html' || lower === 'body') && BEFORE_TYPE.test(out);
      out += type ? `mail-${lower}` : word;
      i += word.length;
      continue;
    }
    out += c;
    i++;
  }
  return out;
}

const STYLE_RULE = 1;
const MEDIA_RULE = 4;
const SUPPORTS_RULE = 12;

function rules(list: CSSRuleList, depth: number): string {
  let out = '';
  for (const rule of list) {
    if (rule.type === STYLE_RULE) {
      const { selectorText, style } = rule as CSSStyleRule;
      const selector = pageSelector(selectorText);
      const body = declarations(style)
        .map(([name, value, important]) => `${name}:${value}${important ? '!important' : ''}`)
        .join(';');
      if (selector && body) out += `${selector}{${body}}\n`;
    } else if ((rule.type === MEDIA_RULE || rule.type === SUPPORTS_RULE) && depth < 4) {
      const { conditionText, media } = rule as CSSMediaRule;
      const head =
        rule.type === MEDIA_RULE ? `@media ${media.mediaText}` : `@supports ${conditionText}`;
      const inner = rules((rule as CSSMediaRule).cssRules, depth + 1);
      if (inner && !FETCHES.test(unescaped(head))) out += `${head}{${inner}}\n`;
    }
    // Imports, fonts, animations and the rest are not needed to read a mail.
  }
  return out;
}

function sheetOf(css: string): string {
  try {
    const sheet = new CSSStyleSheet();
    sheet.replaceSync(css);
    return rules(sheet.cssRules, 0);
  } catch {
    return '';
  }
}

/* ---------- elements ---------- */

function dress(from: Element, to: HTMLElement) {
  for (const { name, value } of from.attributes) {
    if (ATTRIBUTES.has(name)) to.setAttribute(name, value);
    else if (name === 'type' && /^(ol|ul|li)$/.test(to.localName)) to.setAttribute(name, value);
    else if (name === 'background' && DATA_IMAGE.test(value)) to.setAttribute(name, value);
    else if (name === 'role' && /^(presentation|none)$/.test(value)) to.setAttribute(name, value);
  }
  if (from.hasAttribute('style')) {
    for (const [name, value, important] of declarations((from as HTMLElement).style))
      to.style.setProperty(name, value, important);
  }
  if (to.localName === 'a') link(from, to);
  // Only an image that is here is made at all.
  if (to.localName === 'img') to.setAttribute('src', from.getAttribute('src') ?? '');
}

function link(from: Element, to: HTMLElement) {
  try {
    const url = new URL(from.getAttribute('href')?.trim() ?? '');
    if (!LINKS.has(url.protocol)) return;
    to.setAttribute('href', url.href);
    to.setAttribute('target', '_blank');
    to.setAttribute('rel', 'noopener noreferrer');
  } catch {
    // Not a whole address, so there is nowhere for it to go.
  }
}

/**
 * What stands where an image is not there: while images are coming an empty box of its size, and
 * afterwards what it says it shows. Never a broken picture. A dot put there to count readers leaves
 * nothing.
 */
function absent(from: Element, loading: boolean): HTMLElement | null {
  const made = document.createElement('mail-missing');
  for (const [name, value, important] of declarations((from as HTMLElement).style))
    made.style.setProperty(name, value, important);
  const size = (side: 'width' | 'height') => {
    const said = made.style.getPropertyValue(side) || (from.getAttribute(side) ?? '');
    const found = /^\s*(\d+(?:\.\d+)?)\s*(px|%)?\s*$/.exec(said);
    return found ? { n: Number(found[1]), css: `${found[1]}${found[2] ?? 'px'}` } : null;
  };
  const width = size('width');
  const height = size('height');
  if ((width && width.n <= 2) || (height && height.n <= 2)) return null;
  const alt = from.getAttribute('alt')?.trim() ?? '';
  if (loading) {
    if (!width && !height) return null;
    made.style.width = width?.css ?? height!.css;
    made.style.height = height?.css ?? '3em';
    made.setAttribute('aria-hidden', 'true');
  } else {
    if (!alt) return null;
    made.style.removeProperty('width');
    made.style.removeProperty('height');
    made.textContent = alt;
  }
  return made;
}

function copy(from: Node, to: Element, depth: number, loading: boolean) {
  for (const node of from.childNodes) {
    if (node.nodeType === Node.TEXT_NODE) {
      to.append(document.createTextNode((node as Text).data));
      continue;
    }
    if (node.nodeType !== Node.ELEMENT_NODE || depth >= DEPTH) continue;
    const element = node as Element;
    const name = element.localName;
    if (element.namespaceURI !== XHTML || DROP.has(name)) continue;
    if (!KEEP.has(name)) {
      copy(element, to, depth + 1, loading);
      continue;
    }
    if (name === 'img' && !DATA_IMAGE.test(element.getAttribute('src') ?? '')) {
      const stand = absent(element, loading);
      if (stand) to.append(stand);
      continue;
    }
    const made = document.createElement(name);
    dress(element, made);
    copy(element, made, depth + 1, loading);
    to.append(made);
  }
}

export type SafeMail = {
  /** `mail-html` around `mail-body`. */
  page: HTMLElement;
  /** The mail's own styles, rewritten for them. */
  css: string;
};

export function safeMail(html: string, loading = false): SafeMail {
  const source = new DOMParser().parseFromString(html.slice(0, HTML_MAX), 'text/html');
  const page = document.createElement('mail-html');
  const body = document.createElement('mail-body');
  const mode = source.documentElement.getAttribute('data-dm');
  page.setAttribute('data-dm', mode === 'native' || mode === 'keep' ? mode : 'invert');
  page.toggleAttribute('data-loading', loading);
  if (source.body) {
    dress(source.body, body);
    copy(source.body, body, 0, loading);
  }
  page.append(body);
  // The head's styles are the engine's frame styling; the mail's own are in the body.
  const css = [...(source.body?.querySelectorAll('style') ?? [])]
    .filter((s) => s.namespaceURI === XHTML && !s.closest('template, noscript, svg, math'))
    .map((s) => sheetOf(s.textContent ?? ''))
    .join('');
  return { page, css };
}
