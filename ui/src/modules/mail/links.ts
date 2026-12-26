/** Where a mail's link really goes, and when to ask before going there. */

/** Ends that are far more often a file's name than a site's. */
const FILES = /\.(pdf|docx?|xlsx?|pptx?|png|jpe?g|gif|webp|zip|txt|csv|html?|ics|mp4)$/i;
const NAMED =
  /(?:^|[\s(<[])(?:https?:\/\/)?((?:[\p{L}\p{N}-]{1,63}\.){1,8}\p{L}{2,24})(?![\p{L}\p{N}@-])/u;

const bare = (host: string) => host.toLowerCase().replace(/^www\./, '');
const hostOf = (name: string) => {
  try {
    return bare(new URL(`https://${name}`).hostname);
  } catch {
    return '';
  }
};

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
  const said = NAMED.exec(words.slice(0, 500))?.[1];
  if (!said || FILES.test(said)) return null;
  const named = hostOf(said);
  return named && goes !== named && !goes.endsWith(`.${named}`) ? url.hostname : null;
}

type Ask = (title: string, text: string, yes: string, run: () => void) => void;

/** Opens a link from a mail, asking first where it is not what it seems. */
export function followLink(href: string, words: string, ask: Ask, open: (url: string) => void) {
  const host = doubtful(href, words);
  if (host === null) open(href);
  else ask(`This link goes to ${host}`, href.slice(0, 300), 'Open', () => open(href));
}

/* ---------- finding links in plain text ---------- */

/** Text past this is shown without links, and no more links than this are made. */
const LINKED_MAX = 200_000;
const LINKS_MAX = 500;
/** Each part is bounded and starts only at the start of a run, so reading is linear. */
const LINK =
  /(https?:\/\/[^\s<>"]{1,2000})|(?<![\w.+-])([\w.+-]{1,64}@[\w-]{1,63}(?:\.[\w-]{1,63}){1,10})/g;
const TRAILING = new Set('.,;:!?)]}\'');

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
