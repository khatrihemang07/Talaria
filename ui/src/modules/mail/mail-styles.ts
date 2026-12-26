/** What a mail is drawn with, inside its shadow root. */

export const BASE = `
mail-html{display:flow-root;overflow:hidden;background:var(--mail-page);color:var(--mail-ink);
font:14px/1.5 system-ui,-apple-system,Segoe UI,sans-serif;overflow-wrap:anywhere;
-webkit-user-select:text;user-select:text}
mail-body{display:block;padding:10px 12px}
img{max-width:100%;height:auto}
mail-missing{max-width:100%;font-size:12px}
mail-html[data-loading] mail-missing{display:inline-block;box-sizing:border-box;vertical-align:bottom;background:var(--mail-missing);border-radius:4px}
a{color:var(--mail-link)}
a:focus-visible,summary:focus-visible{outline:2px solid var(--mail-link);outline-offset:1px}
td[style*="%" i],th[style*="%" i]{width:auto!important}
`;

/** Turned on by `data-dark` on the page; how, by the engine's reading of the mail (`data-dm`). */
const native = 'mail-html[data-dark][data-dm="native"]';
const invert = 'mail-html[data-dark][data-dm="invert"]';
const pictured = '[style*="url(" i],[background]';
export const DARK = `
mail-html[data-dark]{background:transparent!important}
${native}{color-scheme:dark}
${native} mail-body{color:var(--mail-dark-ink)}
${native} :where(mail-body,mail-body *):where(:not(a):not(a *)){color:var(--mail-dark-ink)!important}
${native} a{color:var(--mail-dark-link)!important}
${native} blockquote,${native} blockquote *:not(a){border-color:var(--mail-dark-line);color:var(--mail-dark-quote)!important}
${native} :is(hr,table,td,th){border-color:var(--mail-dark-line)}
${native} :is(pre,code){background:var(--mail-dark-code)}
mail-html[data-dark][data-dm="keep"]{color-scheme:dark}
${invert}{filter:invert(.91) hue-rotate(180deg)}
${invert} :is(img,picture,${pictured}){filter:invert(1) hue-rotate(180deg)}
${invert} :is(${pictured}) :is(img,picture){filter:none}
`;
