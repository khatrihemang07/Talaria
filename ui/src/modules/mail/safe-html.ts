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
const VALUE_MAX = 1_000;
const ELEMENTS_MAX = 12_000;
const DATA_IMAGE = /^data:image\/(png|jpeg|gif|webp)[;,]/i;
const LINKS = new Set(['http:', 'https:', 'mailto:']);

/* ---------- styles ---------- */

/*
 * A mail's styles are made again from parts that each match a strict pattern: a property from the
 * list below, a plain value, a plain selector. Nothing of the mail's is ever pasted in as it came,
 * not even a name, and what was made is read once more and refused if it says anything else.
 */

/** The most of a mail's style sheets that is read, and the most rules made from it. */
const CSS_MAX = 500_000;
const RULES_MAX = 4_000;
const SELECTOR_MAX = 1_000;

/** What a mail may set. No custom properties, `z-index`, `transform`, offsets or `content`. */
const PROPERTY = new RegExp(
  `^(?:${[
    'align-content|align-items|align-self|justify-content|order|gap|row-gap|column-gap',
    'flex|flex-(?:basis|direction|flow|grow|shrink|wrap)',
    'background-(?:attachment|blend-mode|clip|color|image|origin|position|position-x|position-y|repeat|repeat-x|repeat-y|size)',
    'border-(?:collapse|spacing)|border-(?:(?:top|right|bottom|left)-)?(?:color|style|width)',
    'border-(?:top|bottom)-(?:left|right)-radius|box-shadow|box-sizing',
    'caption-side|clear|color|direction|display|empty-cells|float|opacity|visibility',
    'font-(?:family|size|stretch|style|weight)|font-variant(?:-[a-z]+)?',
    'height|width|min-height|min-width|max-height|max-width',
    'letter-spacing|line-height|list-style-(?:image|position|type)',
    '(?:margin|padding)(?:-(?:top|right|bottom|left))?',
    'overflow|overflow-wrap|overflow-x|overflow-y|position|table-layout',
    'text-(?:align|align-last|decoration|decoration-color|decoration-line|decoration-style|decoration-thickness|indent|overflow|shadow|transform|wrap|wrap-mode|wrap-style)',
    'vertical-align|white-space|white-space-collapse|word-break|word-spacing|word-wrap',
  ].join('|')})$`,
);
const OWN_IMAGE = /url\(\s*(["']?)data:image\/(?:png|jpeg|gif|webp);base64,[a-z0-9+/=]*\1\s*\)/gi;
/** A value once its own images are taken out: nothing that could end a declaration or a rule. */
const VALUE = /^[\p{L}\p{M}\p{N}\s#%.,()'"!+\-*/_]*$/u;
/** Everything that can make CSS ask for something, or work something out from elsewhere. */
const FETCHES =
  /url\s*\(|image-set|image\s*\(|src\s*\(|cross-fade|element\s*\(|paint\s*\(|expression|var\s*\(|env\s*\(|attr\s*\(/i;
/** Margins may not pull a box out of its place. */
const MARGIN = /^\s*(?:auto|inherit|initial|unset|revert|(?:\d+|\d*\.\d+)(?:[a-z]{1,4}|%)?)\s*$/i;

function allowed(name: string, value: string): boolean {
  if (!PROPERTY.test(name)) return false;
  const rest = value.replace(OWN_IMAGE, '');
  if (!VALUE.test(rest) || FETCHES.test(rest)) return false;
  if (name === 'position') return /^\s*(static|relative)\s*$/i.test(value);
  if (name.startsWith('margin'))
    return value
      .trim()
      .split(/\s+/)
      .every((v) => MARGIN.test(v));
  return true;
}

function declarations(style: CSSStyleDeclaration): [string, string, string][] {
  const out: [string, string, string][] = [];
  for (let i = 0; i < style.length; i++) {
    const name = style[i]!;
    if (!PROPERTY.test(name)) continue;
    const value = style.getPropertyValue(name);
    const important = style.getPropertyPriority(name) === 'important' ? 'important' : '';
    if (value && allowed(name, value)) out.push([name, value, important]);
  }
  return out;
}

/*
 * A selector is matched against every element, and some are matched by searching the whole mail for
 * each: `:has()` over a few thousand elements stops the app for minutes. So only these are kept.
 */
const PLAIN_PSEUDO =
  'link|visited|hover|focus|active|first-child|last-child|only-child|first-of-type|last-of-type';
const NAME = String.raw`(?:[-_a-zA-Z0-9]|[^\x00-\x7f])+`;
const ATTRIBUTE = String.raw`\[\s*${NAME}\s*(?:[~|^$*]?=\s*(?:"[^"\\]{0,200}"|'[^'\\]{0,200}'|${NAME})(?:\s+[is])?\s*)?\]`;
const SIMPLE = String.raw`(?:\*|${NAME}|\.${NAME}|#${NAME}|${ATTRIBUTE}|:(?:${PLAIN_PSEUDO}))`;
/** One piece of a compound selector, read where `lastIndex` is. */
const PART = new RegExp(
  [
    String.raw`(?<type>\*|${NAME})`,
    String.raw`(?<named>[.#]${NAME})`,
    `(?<attribute>${ATTRIBUTE})`,
    String.raw`::?(?<element>first-line|first-letter|before|after)(?![-\w(])`,
    String.raw`:(?<root>root)(?![-\w(])`,
    String.raw`:(?<plain>${PLAIN_PSEUDO})(?![-\w(])`,
    String.raw`:(?<nth>(?:nth-child|nth-last-child|nth-of-type)\(\s*(?:odd|even|[+-]?\d{0,4}n(?:\s*[+-]\s*\d{1,4})?|[+-]?\d{1,4})\s*\))`,
    String.raw`:(?<not>not\(\s*${SIMPLE}\s*\))`,
  ].join('|'),
  'uy',
);
/**
 * No `~`: each element is then searched back along all before it, and some thousand of them take
 * a minute. Mail's own designs do without it.
 */
const COMBINATOR = /\s*([>+])\s*|\s+/y;
/** More steps than any mail's own design takes. */
const STEPS_MAX = 8;

type Selector = { text: string; steps: number };

/**
 * One selector of a list, for the two elements standing in for the page's `html` and `body`: null
 * for anything but plain pieces from the lists above.
 */
function complex(source: string): Selector | null {
  let out = '';
  let steps = 1;
  let started = false;
  for (let i = 0; i < source.length; ) {
    PART.lastIndex = i;
    const part = PART.exec(source);
    if (part) {
      const { type, root } = part.groups!;
      const lower = type?.toLowerCase();
      if (type && started) return null;
      if (lower === 'html' || lower === 'body') out += `mail-${lower}`;
      else if (root) out += ':is(mail-html, .-none-)';
      else out += part[0];
      started = true;
      i = PART.lastIndex;
      continue;
    }
    COMBINATOR.lastIndex = i;
    const joined = COMBINATOR.exec(source);
    if (!joined || !started || COMBINATOR.lastIndex >= source.length) return null;
    out += joined[1] ? ` ${joined[1]} ` : ' ';
    steps++;
    started = false;
    i = COMBINATOR.lastIndex;
  }
  return started && steps <= STEPS_MAX ? { text: out, steps } : null;
}

/** The parts of a selector list, split at its own commas. */
function split(selector: string): string[] {
  return (
    selector.match(
      /(?:"[^"]*"|'[^']*'|\((?:"[^"]*"|'[^']*'|[^()"'])*\)|\[(?:"[^"]*"|'[^']*'|[^\]"'])*\]|[^,"'()[\]])+/g,
    ) ?? []
  );
}

function readSelector(selector: string): Selector | null {
  if (selector.length > SELECTOR_MAX || /[{}\\;@<]/.test(selector)) return null;
  const parts = split(selector);
  if (parts.join(',') !== selector) return null;
  const made = parts.map((p) => complex(p.trim()));
  if (made.some((m) => !m)) return null;
  return {
    text: made.map((m) => m!.text).join(', '),
    steps: made.reduce((all, m) => all + m!.steps, 0),
  };
}

export const pageSelector = (selector: string): string | null =>
  readSelector(selector)?.text ?? null;

const STYLE_RULE = 1;
const MEDIA_RULE = 4;
const MEDIA = /^[a-z0-9\s(),:.\-/<>=]{1,300}$/i;

type Made = { css: string; shape: string; left: number; work: number };

function rules(list: CSSRuleList, depth: number, made: Made) {
  for (const rule of list) {
    if (made.left <= 0) return;
    if (rule.type === STYLE_RULE) {
      const { selectorText, style } = rule as CSSStyleRule;
      const selector = readSelector(selectorText);
      const body = declarations(style)
        .map(([name, value, important]) => `${name}:${value}${important ? '!important' : ''}`)
        .join(';');
      if (!selector || !body) continue;
      made.left--;
      made.work += selector.steps;
      made.css += `${selector.text}{${body}}\n`;
      made.shape += 's';
    } else if (rule.type === MEDIA_RULE && depth < 3) {
      const media = (rule as CSSMediaRule).media.mediaText;
      if (!MEDIA.test(media)) continue;
      const before = { ...made };
      made.left--;
      made.css += `@media ${media}{\n`;
      made.shape += 'm(';
      rules((rule as CSSMediaRule).cssRules, depth + 1, made);
      // Nothing in it that could be kept: no rule at all.
      if (made.shape === `${before.shape}m(`) Object.assign(made, before);
      else {
        made.css += '}\n';
        made.shape += ')';
      }
    }
    // Imports, fonts, animations and the rest are not needed to read a mail.
  }
}

/** The kinds of the rules in a sheet, in order, as `rules` writes them. */
const shapeOf = (list: CSSRuleList): string =>
  [...list]
    .map((rule) => {
      if (rule.type === MEDIA_RULE) return `m(${shapeOf((rule as CSSMediaRule).cssRules)})`;
      if (rule.type !== STYLE_RULE) return '?';
      const { style } = rule as CSSStyleRule;
      for (let i = 0; i < style.length; i++) if (!PROPERTY.test(style[i]!)) return '?';
      return 's';
    })
    .join('');

const parsed = (css: string): CSSRuleList => {
  const sheet = new CSSStyleSheet();
  sheet.replaceSync(css);
  return sheet.cssRules;
};

/**
 * How many times a selector's step may be tried against an element before the mail's sheets are
 * left out: opening any mail stays within two seconds.
 */
const WORK_MAX = 30_000_000;

/**
 * Refused whole if, read again, it is not exactly the rules that were made, or if matching them
 * against a mail of so many elements would take too long.
 */
export function sheetOf(css: string, elements = 1): string {
  try {
    const made: Made = { css: '', shape: '', left: RULES_MAX, work: 0 };
    rules(parsed(css), 0, made);
    if (made.work * elements > WORK_MAX) return '';
    return shapeOf(parsed(made.css)) === made.shape ? made.css : '';
  } catch {
    return '';
  }
}

/* ---------- long words ---------- */

/** A run without a space past this takes seconds to lay out. */
const RUN_MAX = 5_000;
const PIECE = 1_000;

/** Gives such a run places to break, which show nothing and lose nothing. */
export const breakable = (text: string) =>
  text.length <= RUN_MAX
    ? text
    : text.replace(/\S+/g, (run) => {
        if (run.length <= RUN_MAX) return run;
        const pieces: string[] = [];
        for (let at = 0; at < run.length; at += PIECE) pieces.push(run.slice(at, at + PIECE));
        return pieces.join('\u200b');
      });

function breakRuns(under: Element) {
  // Comments taken out leave words in pieces, which lay out as one.
  under.normalize();
  const walker = document.createTreeWalker(under, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode() as Text | null; node; node = walker.nextNode() as Text | null) {
    if (node.data.length > RUN_MAX) node.data = breakable(node.data);
  }
}

/* ---------- elements ---------- */

/*
 * A form's fields can stand in for its own properties: with `<input name="childNodes">` inside,
 * `form.childNodes` is that input. So what is read of the mail is read through the prototypes.
 */
const getter = <T>(on: object, name: string) => {
  const get = Object.getOwnPropertyDescriptor(on, name)!.get!;
  return (from: unknown) => get.call(from) as T;
};
const childNodesOf = getter<NodeListOf<ChildNode>>(Node.prototype, 'childNodes');
const nodeTypeOf = getter<number>(Node.prototype, 'nodeType');
const localNameOf = getter<string>(Element.prototype, 'localName');
const namespaceOf = getter<string | null>(Element.prototype, 'namespaceURI');
const attributesOf = getter<NamedNodeMap>(Element.prototype, 'attributes');
const textOf = getter<string | null>(Node.prototype, 'textContent');
const attribute = (from: Element, name: string) =>
  Element.prototype.getAttribute.call(from, name) as string | null;

function dress(from: Element, to: HTMLElement) {
  for (const { name, value } of attributesOf(from)) {
    // A selector may read a value through for every rule, so none is long.
    if (ATTRIBUTES.has(name)) to.setAttribute(name, value.slice(0, VALUE_MAX));
    else if (name === 'type' && /^(ol|ul|li)$/.test(to.localName)) to.setAttribute(name, value);
    else if (name === 'background' && DATA_IMAGE.test(value)) to.setAttribute(name, value);
    else if (name === 'role' && /^(presentation|none)$/.test(value)) to.setAttribute(name, value);
  }
  if (attribute(from, 'style') !== null) {
    for (const [name, value, important] of declarations((from as HTMLElement).style))
      to.style.setProperty(name, value, important);
  }
  if (to.localName === 'a') link(from, to);
  // Only an image that is here is made at all.
  if (to.localName === 'img') to.setAttribute('src', attribute(from, 'src') ?? '');
}

function link(from: Element, to: HTMLElement) {
  try {
    const url = new URL(attribute(from, 'href')?.trim() ?? '');
    if (!LINKS.has(url.protocol)) return;
    to.setAttribute('href', url.href);
    to.setAttribute('target', '_blank');
    to.setAttribute('rel', 'noopener noreferrer');
    to.setAttribute('draggable', 'false');
    // Where it goes, never what the mail would rather say.
    to.setAttribute('title', url.href);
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
    const said = made.style.getPropertyValue(side) || (attribute(from, side) ?? '');
    const found = /^\s*(\d+(?:\.\d+)?)\s*(px|%)?\s*$/.exec(said);
    return found ? { n: Number(found[1]), css: `${found[1]}${found[2] ?? 'px'}` } : null;
  };
  const width = size('width');
  const height = size('height');
  if ((width && width.n <= 2) || (height && height.n <= 2)) return null;
  const alt = attribute(from, 'alt')?.trim() ?? '';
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
  for (const node of childNodesOf(from)) {
    const type = nodeTypeOf(node);
    if (type === Node.TEXT_NODE) {
      to.append(document.createTextNode(textOf(node) ?? ''));
      continue;
    }
    if (type !== Node.ELEMENT_NODE || depth >= DEPTH) continue;
    const element = node as Element;
    const name = localNameOf(element);
    // Form fields and the rest of `DROP` go before anything of theirs is looked at.
    if (namespaceOf(element) !== XHTML || DROP.has(name)) continue;
    if (!KEEP.has(name)) {
      copy(element, to, depth + 1, loading);
      continue;
    }
    if (name === 'img' && !DATA_IMAGE.test(attribute(element, 'src') ?? '')) {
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
  // An image named `body` stands in for `document.body`, so the element is asked for.
  const root = Document.prototype.querySelector.call(source, 'html') as Element | null;
  const from = Document.prototype.querySelector.call(source, 'body') as Element | null;
  const mode = root ? attribute(root, 'data-dm') : null;
  page.setAttribute('data-dm', mode === 'native' || mode === 'keep' ? mode : 'invert');
  page.toggleAttribute('data-loading', loading);
  let styles = '';
  if (from) {
    dress(from, body);
    copy(from, body, 0, loading);
    // The head's styles are the engine's frame styling; the mail's own are in the body.
    for (const style of Element.prototype.querySelectorAll.call(from, 'style')) {
      const element = style as Element;
      if (namespaceOf(element) !== XHTML) continue;
      if (Element.prototype.closest.call(element, 'template, noscript, svg, math')) continue;
      const text = textOf(element) ?? '';
      if (styles.length + text.length > CSS_MAX) break;
      styles += `${text}\n`;
    }
  }
  // A mail's own words for what a link is would hide where it goes.
  for (const inside of body.querySelectorAll('a[href] [title]')) inside.removeAttribute('title');
  page.append(body);
  const elements = body.getElementsByTagName('*').length + 1;
  // Past this, laying a mail out stalls the app whatever its styles: its plain words are shown.
  if (elements > ELEMENTS_MAX) throw new Error('Too large a mail to draw.');
  breakRuns(body);
  return { page, css: styles ? sheetOf(styles, elements) : '' };
}
