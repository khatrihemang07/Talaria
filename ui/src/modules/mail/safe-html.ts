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
/** The most kept of an attribute: what a selector can match on is shorter. */
const VALUE_MAX = 1_000;
const MATCHED_MAX = 200;
const ELEMENTS_MAX = 12_000;
const SIZES = new Set([
  'width',
  'height',
  'border',
  'cellpadding',
  'cellspacing',
  'colspan',
  'rowspan',
  'span',
]);
/** Attributes that say how large: a number past the limit is brought down to it. */
function sized(name: string, value: string) {
  const most = /span$/.test(name) ? 1_000 : 10_000;
  const number = Number.parseFloat(value);
  return number > most ? String(most) : value.slice(0, MATCHED_MAX);
}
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
    'background-(?:attachment|clip|color|image|origin|position|position-x|position-y|repeat|repeat-x|repeat-y|size)',
    'border-(?:collapse|spacing)|border-(?:(?:top|right|bottom|left)-)?(?:color|style|width)',
    'border-(?:top|bottom)-(?:left|right)-radius|box-sizing',
    'caption-side|clear|color|direction|display|empty-cells|float|opacity|visibility',
    'font-(?:family|size|stretch|style|weight)|font-variant(?:-[a-z]+)?',
    'height|width|min-height|min-width|max-height|max-width',
    'letter-spacing|line-height|list-style-(?:image|position|type)',
    '(?:margin|padding)(?:-(?:top|right|bottom|left))?',
    'overflow|overflow-wrap|overflow-x|overflow-y|position|table-layout',
    'text-(?:align|align-last|decoration|decoration-color|decoration-line|indent|overflow|transform|wrap|wrap-mode|wrap-style)',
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
/**
 * Grid nested in grid takes WebKit twice as long at every level, and so does flex in flex once a
 * height is a share of the one around it, so neither is kept. Mail is laid out with tables.
 */
const DISPLAY =
  /^\s*(?:none|block|inline|inline-block|list-item|table|inline-table|table-(?:row|cell|row-group|header-group|footer-group|column|column-group|caption)|inherit|initial|unset|revert)\s*$/i;
const MARGIN = /^\s*(?:auto|inherit|initial|unset|revert|(?:\d+|\d*\.\d+)(?:[a-z]{1,4}|%)?)\s*$/i;

/* What is painted can cost as much as what is matched: shadows and layers of them stall WebKit. */

const LENGTH_MAX = 10_000;
const FONT_MAX = 200;
const STOPS_MAX = 8;
/** Pixels to one of each unit, roughly: enough to say what is past the limit. */
const UNITS: Record<string, number> = {
  '': 1,
  px: 1,
  pt: 4 / 3,
  pc: 16,
  in: 96,
  cm: 38,
  mm: 4,
  q: 1,
  em: 16,
  rem: 16,
  ex: 8,
  ch: 8,
  '%': 1,
  vw: 10,
  vh: 10,
  vmin: 10,
  vmax: 10,
  deg: 1,
  turn: 360,
  rad: 58,
  grad: 1,
};
const NUMBER = /(\d*\.?\d+(?:e[+-]?\d+)?)(%|[a-z]*)/gi;

function withinSize(value: string): boolean {
  // Colours written in hex are not numbers.
  for (const [, n, unit] of value.replace(/#[0-9a-f]+/gi, '').matchAll(NUMBER)) {
    const each = UNITS[unit!.toLowerCase()];
    if (each === undefined || Number(n) * each > LENGTH_MAX) return false;
  }
  return true;
}

/**
 * Room inside a box said in shares of the box around it, and heights said so, are worked out again
 * at every level of nesting, each time for everything within: twenty levels stop the app. Such room
 * is said in pixels instead, as for a mail 600 wide; such heights are left out.
 */
const PADDING_WIDTH = 600;
const HEIGHT = /^(?:min-|max-)?height$/;
const SPACING_MAX = 100;

function inPixels(padding: string): string {
  return padding.replace(
    /(\d*\.?\d+)%/g,
    (_, share) => `${Math.min(60, Math.round((Number(share) * PADDING_WIDTH) / 100))}px`,
  );
}

function spacedWithin(value: string): boolean {
  return [...value.matchAll(NUMBER)].every(
    ([, n, unit]) => Number(n) * (UNITS[unit!.toLowerCase()] ?? Infinity) <= SPACING_MAX,
  );
}

/** A value split at the commas that are not inside brackets or quotes. */
function layers(value: string): string[] {
  const out = [''];
  let depth = 0;
  let quote = '';
  for (const c of value) {
    if (quote) quote = c === quote ? '' : quote;
    else if (c === '"' || c === "'") quote = c;
    else if (c === '(') depth++;
    else if (c === ')') depth--;
    else if (c === ',' && !depth) {
      out.push('');
      continue;
    }
    out[out.length - 1] += c;
  }
  return out;
}

/** One plain gradient of a few colours. */
function plainGradient(value: string): boolean {
  const found = /^\s*(?:linear|radial)-gradient\((.*)\)\s*$/is.exec(value);
  if (!found || /gradient/i.test(found[1]!)) return false;
  const parts = layers(found[1]!);
  const shape = /^\s*(?:to\s|at\s|circle|ellipse|closest|farthest|[-\d.]+(?:deg|turn|rad|grad))/i;
  return parts.length - (shape.test(parts[0]!) ? 1 : 0) <= STOPS_MAX;
}

function allowed(name: string, value: string): boolean {
  if (!PROPERTY.test(name)) return false;
  const rest = value.replace(OWN_IMAGE, '');
  if (!VALUE.test(rest) || FETCHES.test(rest) || /calc\s*\(/i.test(rest)) return false;
  if (!withinSize(rest)) return false;
  if (name.startsWith('background')) {
    if (layers(value).length > 1) return false;
    if (name === 'background-image' && /\(/.test(rest) && !plainGradient(value)) return false;
    if (name === 'background-image' && /gradient/i.test(rest) && !plainGradient(value))
      return false;
  }
  if (name === 'list-style-image' && /gradient/i.test(rest)) return false;
  if (name === 'display') return DISPLAY.test(value);
  if (HEIGHT.test(name) && value.includes('%')) return false;
  if (name === 'letter-spacing' || name === 'word-spacing') return spacedWithin(value);
  // Patterned lines are drawn piece by piece, for as long as the words are.
  if (name === 'text-decoration' && /wavy|dotted|dashed|double|\d/i.test(rest)) return false;
  if (name === 'position') return /^\s*(static|relative)\s*$/i.test(value);
  if (name.startsWith('margin'))
    return value
      .trim()
      .split(/\s+/)
      .every((v) => MARGIN.test(v));
  return true;
}

/**
 * A size in shares of the one around it grows with every level of nesting, so each is held to the
 * largest there may be.
 */
function bounded(size: string): string {
  const value = size.trim().toLowerCase();
  if (value === 'larger') return `min(1.2em, ${FONT_MAX}px)`;
  if (/^[\d.e+-]+(?:px|pt|pc|in|cm|mm|q)?$/.test(value)) {
    const [, n, unit] = /^([\d.e+-]+)([a-z]*)$/.exec(value)!;
    return Number(n) * (UNITS[unit!] ?? 1) > FONT_MAX ? `${FONT_MAX}px` : size;
  }
  return /^[\d.e+-]+(?:%|[a-z]+)$/.test(value) ? `min(${size}, ${FONT_MAX}px)` : size;
}

function declarations(style: CSSStyleDeclaration): [string, string, string][] {
  const out: [string, string, string][] = [];
  for (let i = 0; i < style.length; i++) {
    const name = style[i]!;
    if (!PROPERTY.test(name)) continue;
    const said = style.getPropertyValue(name);
    const value = name.startsWith('padding') ? inPixels(said) : said;
    const important = style.getPropertyPriority(name) === 'important' ? 'important' : '';
    if (value && allowed(name, value))
      out.push([name, name === 'font-size' ? bounded(value) : value, important]);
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
/*
 * `=`, `^=` and `$=` look no further than what they are given; `*=`, `~=` and `|=` search the whole
 * value, for every element. `alt` and `title` stay long, so nothing may match on them.
 */
const WANTED = String.raw`(?:"[^"\\]{0,100}"|'[^'\\]{0,100}'|[-_a-zA-Z0-9]{1,100})`;
const MATCHED = String.raw`(?!(?:[Aa][Ll][Tt]|[Tt][Ii][Tt][Ll][Ee])(?![-\w]))${NAME}`;
const ATTRIBUTE = String.raw`\[\s*${MATCHED}\s*(?:[\^$]?=\s*${WANTED}(?:\s+[is])?\s*)?\]`;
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

/** `beside`: steps tried once for an element. `up`: steps tried against all that holds it. */
type Selector = { text: string; steps: number; beside: number; up: number };

/**
 * One selector of a list, for the two elements standing in for the page's `html` and `body`: null
 * for anything but plain pieces from the lists above.
 */
function complex(source: string): Selector | null {
  let out = '';
  let steps = 1;
  let up = 0;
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
    if (!joined[1]) up++;
    started = false;
    i = COMBINATOR.lastIndex;
  }
  return started && steps <= STEPS_MAX ? { text: out, steps, beside: steps - up, up } : null;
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
    beside: made.reduce((all, m) => all + m!.beside, 0),
    up: made.reduce((all, m) => all + m!.up, 0),
  };
}

export const pageSelector = (selector: string): string | null =>
  readSelector(selector)?.text ?? null;

const STYLE_RULE = 1;
const MEDIA_RULE = 4;
const MEDIA = /^[a-z0-9\s(),:.\-/<>=]{1,300}$/i;

type Made = {
  css: string;
  shape: string;
  left: number;
  beside: number;
  up: number;
  /** Selectors of the rules that set opacity, and whether any may. */
  faded: string[];
  fades: boolean;
};

function rules(list: CSSRuleList, depth: number, made: Made) {
  for (const rule of list) {
    if (made.left <= 0) return;
    if (rule.type === STYLE_RULE) {
      const { selectorText, style } = rule as CSSStyleRule;
      const selector = readSelector(selectorText);
      const body = declarations(style)
        .filter(([name]) => made.fades || name !== 'opacity')
        .map(([name, value, important]) => `${name}:${value}${important ? '!important' : ''}`)
        .join(';');
      if (!selector || !body) continue;
      made.left--;
      made.beside += selector.beside;
      made.up += selector.up;
      if (/(^|;)opacity:/.test(body)) made.faded.push(selector.text);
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
const WORK_MAX = 60_000_000;

/**
 * Refused whole if, read again, it is not exactly the rules that were made, or if matching them
 * against the mail would take too long. `depths` is how deep its elements lie, added up: a step
 * that looks up through what holds an element may go that far.
 */
export function sheetOf(css: string, elements = 1, depths = elements): string {
  return made(css, elements, depths, true).css;
}

function made(css: string, elements: number, depths: number, fades: boolean): Made {
  const out: Made = { css: '', shape: '', left: RULES_MAX, beside: 0, up: 0, faded: [], fades };
  const none = { ...out, faded: [] };
  try {
    rules(parsed(css), 0, out);
    if (out.beside * elements + out.up * depths > WORK_MAX) return none;
    return shapeOf(parsed(out.css)) === out.shape ? out : none;
  } catch {
    return none;
  }
}

/** Each see-through element is painted apart, and one inside another again, so there are few. */
const FADED_MAX = 200;

/** The mail's styles, without any opacity if too much of the mail would be see-through. */
function styled(css: string, body: HTMLElement, page: HTMLElement, elements: number): string {
  const depths = depthsUnder(body);
  const sheet = css ? made(css, elements, depths, true) : null;
  const faded = new Set<Element>(
    [...body.querySelectorAll<HTMLElement>('[style*="opacity"]')].filter((e) => e.style.opacity),
  );
  if (body.style.opacity) faded.add(body);
  for (const selector of sheet?.faded ?? []) {
    const plain = selector.replace(/::?(first-line|first-letter|before|after)/g, '') || '*';
    for (const found of page.querySelectorAll(plain)) faded.add(found);
    if (faded.size > FADED_MAX) break;
  }
  if (faded.size <= FADED_MAX) return sheet?.css ?? '';
  for (const element of [body, ...body.querySelectorAll<HTMLElement>('[style]')])
    element.style.removeProperty('opacity');
  return css ? made(css, elements, depths, false).css : '';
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
    if (name === 'height' && value.includes('%')) continue;
    if (ATTRIBUTES.has(name)) {
      const most = name === 'alt' || name === 'title' ? VALUE_MAX : MATCHED_MAX;
      to.setAttribute(name, SIZES.has(name) ? sized(name, value) : value.slice(0, most));
    } else if (name === 'type' && /^(ol|ul|li)$/.test(to.localName)) to.setAttribute(name, value);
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

function depthsUnder(element: Element, depth = 1): number {
  let all = depth;
  for (const child of element.children) all += depthsUnder(child, depth + 1);
  return all;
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
  return { page, css: styled(styles, body, page, elements) };
}
