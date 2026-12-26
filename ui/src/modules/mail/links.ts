/** Where a mail's link really goes, and when to ask before going there. */

/** Ends that are far more often a file's name than a site's. */
const FILES =
  /\.(pdf|docx?|xlsx?|pptx?|png|jpe?g|gif|webp|zip|txt|csv|html?|php|aspx?|js|css|json|xml|ics|mp4|md)$/i;
/** Hosts where anyone can have a name, so the whole of it has to match. */
const SHARED = [
  'github.io',
  'gitlab.io',
  'vercel.app',
  'netlify.app',
  'pages.dev',
  'workers.dev',
  'herokuapp.com',
  'appspot.com',
  'web.app',
  'firebaseapp.com',
  'blogspot.com',
  'cloudfront.net',
  'amazonaws.com',
  'azurewebsites.net',
  'onrender.com',
  'glitch.me',
  'sharepoint.com',
];
/** Second parts under a country's two letters that are no one's own name. */
const PUBLIC = /^(co|com|org|net|ac|gov|edu|or|ne)$/;

/** Characters that show nothing, and dots that are not the plain one. */
const UNSEEN = /[\u00ad\u200b-\u200f\u2060-\u2064\ufeff]/g;
const DOTS = /[\u3002\uff0e\uff61\u2024\ufe52]/g;
const BLANKS = /[\s\u2800]+/g;
/**
 * The ends a site's name commonly has. A dot with space round it is read as part of a name only
 * before one of these, so that the end of a sentence is not taken for one.
 */
const COMMON =
  'com|org|net|io|co|in|uk|de|app|dev|bank|gov|edu|info|me|fr|au|ca|us|eu|nl|es|it|ch|se|jp|br|ai|xyz|shop|online|site|biz|example';
/** Written like a site, and not one. */
const NOT_SITES = /^(?:asp|ado|vb|ml)\.net$/i;
const SPACED = new RegExp(
  `(?<![\\p{L}\\p{N}-])([\\p{L}\\p{N}-]{2,63}) ?\\. ?(?=(?:${COMMON})(?![\\p{L}\\p{N}-]))`,
  'gu',
);
/** A mail address: whom it names is not where a link goes. */
const ADDRESS = /(?<![\p{L}\p{N}._+-])[\p{L}\p{N}._+-]{1,64}@[\p{L}\p{N}.-]{1,253}/gu;
const HOST =
  /^(?:[\p{L}\p{M}\p{N}-]{1,63}\.){1,20}(?:\p{L}[\p{L}\p{M}]{1,23}|xn--[a-z0-9-]{2,59})$/u;

const bare = (host: string) => host.toLowerCase().replace(/^www\./, '');
const hostOf = (name: string) => {
  try {
    return bare(new URL(`https://${name}`).hostname);
  } catch {
    return '';
  }
};

/** Every name in the words that reads as a site's, however it is spaced or dotted. */
export function hostsIn(words: string): string[] {
  const text = words
    .replace(UNSEEN, '')
    .replace(DOTS, '.')
    .replace(BLANKS, ' ')
    .replace(SPACED, '$1.')
    // A braille blank may stand before the dot itself.
    .replace(/ (?=\.[\p{L}\p{N}])/gu, '')
    .replace(ADDRESS, ' ');
  const found = new Set<string>();
  for (const token of text.split(/[^\p{L}\p{M}\p{N}.-]+/u)) {
    let from = 0;
    let to = token.length;
    while (from < to && (token[from] === '.' || token[from] === '-')) from++;
    while (to > from && (token[to - 1] === '.' || token[to - 1] === '-')) to--;
    const name = token.slice(from, to);
    if (name.length > 253 || !HOST.test(name) || FILES.test(name) || NOT_SITES.test(name)) continue;
    const host = hostOf(name);
    if (host) found.add(host);
  }
  return [...found];
}

/** The part of a host that is someone's own. */
function registered(host: string): string {
  const parts = host.split('.');
  const country = parts.length > 2 && parts.at(-1)!.length === 2 && PUBLIC.test(parts.at(-2)!);
  return parts.slice(country ? -3 : -2).join('.');
}

function belongs(goes: string, said: string) {
  if (SHARED.some((s) => said === s || said.endsWith(`.${s}`)))
    return goes === said || goes.endsWith(`.${said}`);
  return registered(goes) === registered(said);
}

/**
 * The host to name before opening, if the link needs asking about: its words name another one, or
 * its address carries a user's name in front, which reads like the site.
 */
export function doubtful(href: string, words: string): string | null {
  let url: URL;
  try {
    url = new URL(href);
  } catch {
    return null;
  }
  if (url.protocol === 'mailto:') return null;
  const goes = bare(url.hostname);
  if (url.username || url.password) return url.hostname;
  return hostsIn(words).every((said) => belongs(goes, said)) ? null : url.hostname;
}

/** A link's words as the reader sees them: what is hidden or too small to read is left out. */
export function seen(element: Element): string {
  let out = '';
  for (const node of element.childNodes) {
    const holder = getComputedStyle(element);
    if (node.nodeType === Node.TEXT_NODE) {
      const small = Number.parseFloat(holder.fontSize) < 3;
      const unseen = holder.visibility === 'hidden' || holder.opacity === '0';
      if (!small && !unseen) out += node.textContent;
    } else if (node instanceof Element) {
      const { display } = getComputedStyle(node);
      if (display === 'none') continue;
      // What starts its own line is a word of its own.
      const apart = node.localName === 'br' || /^(block|table|flex|grid|list-item)/.test(display);
      out += apart ? ` ${seen(node)} ` : seen(node);
    }
  }
  return out;
}

type Ask = (title: string, text: string, yes: string, run: () => void) => void;

const question = (ask: Ask, host: string, href: string, open: (url: string) => void) =>
  ask(host ? `This link goes to ${host}` : 'Open this link?', href.slice(0, 300), 'Open', () =>
    open(href),
  );

/** Opens a link from a mail, asking first where it is not what it seems. */
export function followLink(href: string, words: string, ask: Ask, open: (url: string) => void) {
  const host = doubtful(href, words);
  if (host === null) open(href);
  else question(ask, host, href, open);
}

/**
 * Every way of pressing a link leads here, so none goes round the question: a click, a middle
 * click, and a right click or long press, which offers this in place of the system's own menu.
 */
export function pressLink(
  event: Event,
  href: string,
  words: () => string,
  ask: Ask,
  open: (url: string) => void,
) {
  event.preventDefault();
  // Not every browser focuses what is pressed, and a question gives focus back to what had it.
  const pressed = event.composedPath()[0];
  const link = pressed instanceof Element ? pressed.closest('a') : null;
  link?.focus({ preventScroll: true });
  if (event.type === 'contextmenu') {
    let host = '';
    try {
      host = new URL(href).hostname;
    } catch {
      return;
    }
    question(ask, host, href, open);
  } else if (event.type === 'click' || (event as MouseEvent).button === 1) {
    followLink(href, words(), ask, open);
  }
}

/* ---------- finding links in plain text ---------- */

/** Text past this is shown without links, and no more links than this are made. */
const LINKED_MAX = 200_000;
const LINKS_MAX = 500;
/** Each part is bounded and starts only at the start of a run, so reading is linear. */
const LINK =
  /(https?:\/\/[^\s<>"]{1,2000})|(?<![\w.+-])([\w.+-]{1,64}@[\w-]{1,63}(?:\.[\w-]{1,63}){1,10})/g;
const TRAILING = new Set(".,;:!?)]}'");

export type Part = { text: string; href?: string };

export function linkParts(text: string): Part[] {
  const out: Part[] = [];
  let at = 0;
  let found = 0;
  for (const match of text.slice(0, LINKED_MAX).matchAll(LINK)) {
    if (found++ >= LINKS_MAX) break;
    let link = match[0];
    // The full stop after an address is the sentence's.
    let end = link.length;
    while (end > 0 && TRAILING.has(link[end - 1]!)) end--;
    link = link.slice(0, end);
    if (/^https?:\/\/$/i.test(link) || !link) continue;
    out.push({ text: text.slice(at, match.index) });
    out.push({ text: link, href: match[1] ? link : `mailto:${link}` });
    at = match.index + link.length;
  }
  out.push({ text: text.slice(at) });
  return out;
}
