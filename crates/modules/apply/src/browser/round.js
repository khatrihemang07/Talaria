// One round in ego-browser: Rust puts `const CFG = {...};` in front and writes the whole to
// `ego-browser nodejs`. Values arrive only that way, never as arguments or variables.
//
// The script runs inside the browser's own process, which ending our client does not end. So it
// ends itself: when the file `CFG.halt` appears, or when its time is up.

const fs = await import("node:fs");
const END = Date.now() + CFG.limit;
const watch = setInterval(() => {
  if (Date.now() > END || fs.existsSync(CFG.halt)) process.exit(3);
}, 100);

const out = (value) => console.log("__TALARIA__" + JSON.stringify(value));
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));
const first = (error) => String(error?.message ?? error).split("\n")[0];
const PROBE = "zq7probe";

let task, page;
// The tab that opened the one worked on.
let opener = null;
const notes = [];
// What each action of a `do` did, and to what.
const done = [];

const full = async () => asWritten(await page.snapshot({ scope: "full_page" }));
// ego lite 0.6.6 writes `@12 role:button[name="Next"]`, `textbox @4 css:input[..] [empty]` and
// bare quoted words. Everything here reads `button "Next" [ref=12]` and `text ".."`, which older
// versions wrote and which passes through unchanged. A page's own words stand in quotes, so none
// of them is taken for an element.
function asWritten(snapshot) {
  const ROLES = { anchor: "link", clickable: "generic" };
  const role = (name) => ROLES[name] ?? name;
  // The ref stands alone, with a frame's address; what else is said follows. A selector comes
  // last, where it is cut off before the agent reads the line.
  const marked = (name, label, ref, attrs, css) => {
    const all = [...(attrs ?? "").matchAll(/\[([^\]]*)\]/g)].map((m) => m[1]);
    const first = [`ref=${ref}`, ...all.filter((a) => a.startsWith("url="))];
    const rest = all.filter((a) => !a.startsWith("url="));
    const selector = css ? [`loc=css:${css}`] : [];
    const marks = rest.length ? [first, [...rest, ...selector]] : [[...first, ...selector]];
    const written = marks.map((m) => `[${m.join(", ")}]`).join(" ");
    return `${role(name)}${label === undefined ? "" : ` "${label}"`} ${written}`;
  };
  const rewrite = (whole) => {
    // A link's words may stand after its address, `anchor @16 [url=/apply] "Apply now"`, also when
    // it has a name before: `anchor "Apply on our site" @16 [url=/apply] "Apply"`.
    const after = whole.match(/^([\w-]+(?: "[^"]*")? @\d+ .*?\]) "(.*)"$/);
    const line = after ? after[1] : whole;
    const said = after?.[2];
    if (line.startsWith('"')) return `text ${line}`;
    if (line.startsWith('label "')) return `text ${line.slice("label ".length)}`;
    let m = line.match(/^@(\d+) role:([\w-]+)(?:\[name="(.*?)"\])?((?: \[[^\]]*\])*)$/);
    if (m) return marked(m[2], m[3], m[1], m[4]);
    // An option of a list: `listboxoption @6 role:option[name="India"]`.
    m = line.match(/^([\w-]+) @(\d+) role:[\w-]+(?:\[name="(.*?)"\])?((?: \[[^\]]*\])*)$/);
    if (m) return marked(m[1], m[3], m[2], m[4]);
    m = line.match(/^([\w-]+) @(\d+) css:(.*?)((?: \[[^\]]*\])*)$/);
    if (m) return marked(m[1], m[3].match(/\[aria-label="(.*?)"\]/)?.[1] ?? said, m[2], m[4], m[3]);
    m = line.match(/^([\w-]+)(?: "(.*)")? @(\d+)(?: "(.*)")?((?: \[[^\]]*\])*)$/);
    if (m) return marked(m[1], m[2] ?? m[4] ?? said, m[3], m[5]);
    // Whatever else is said of it, what has a ref can be clicked.
    m = line.match(/^([\w-]+)(?: "([^"]*)")? @(\d+) (?:role:|css:|\[)/);
    if (m) return marked(m[1], m[2] ?? line.match(/\[(?:aria-label|name)="(.*?)"\]/)?.[1] ?? said, m[3]);
    return whole;
  };
  return snapshot
    .split("\n")
    .map((line) => {
      const body = line.trimStart();
      return line.slice(0, line.length - body.length) + rewrite(body);
    })
    .join("\n");
}

// How much a reader would see: the words of a snapshot.
const words = (snapshot) => (snapshot.match(/"[^"\n]*"/g) ?? []).join("").replace(/"/g, "");
const empty = (snapshot) => words(snapshot).length < 25 && !/(textbox|combobox|button|checkbox|radio)/.test(snapshot);
const busy = (snapshot) => words(snapshot).length < 200 && /loading|please wait|just a moment/i.test(words(snapshot));

const labels = async () => (await task.tabs()).map((tab) => tab.label).filter(Boolean);

// The tabs of the job, oldest first: labels are numbered as tabs are opened. A tab the user opened
// is theirs, never followed and never fallen back on.
const ours = async () =>
  (await task.tabs())
    .filter((tab) => tab.label && tab.openedBy !== "unknown")
    .map((tab) => tab.label)
    .sort((a, b) => Number(a.slice(1)) - Number(b.slice(1)));

const gone = async () => !(await labels()).includes(page.label);

// The page worked on has closed, as a sign-in window closes itself: go on with the one that opened
// it, else the newest, else a new one for the job. `false` when it is still there.
async function fallBack() {
  if (!(await gone())) return false;
  const open_ = await ours();
  if (open_.length) {
    const label = open_.includes(opener) ? opener : open_.at(-1);
    notes.push(label === opener ? "The page closed itself. This is the one that opened it." : "The page closed itself. This is the last one open.");
    page = task.page(label);
  } else {
    page = await task.newPage();
    notes.push("The page closed itself. A new one was opened for the job.");
    await open();
  }
  opener = null;
  return true;
}

// For what only fails because the page closed under it.
const unlessGone = async (error) => {
  if (!(await gone())) throw error;
};

// Waits until the page stops changing and shows something, at most `CFG.settle` ms.
async function settle() {
  const end = Date.now() + CFG.settle;
  let last = null;
  let same = 0;
  for (;;) {
    let now;
    if (await fallBack()) {
      last = null;
      same = 0;
    }
    try {
      now = await full();
    } catch (error) {
      now = "error " + first(error);
      await dialogs(undefined, false).catch(unlessGone);
    }
    same = now === last ? same + 1 : 0;
    last = now;
    if (same >= 2 && !empty(now) && !busy(now)) return now;
    if (Date.now() > end) return now;
    await sleep(350);
  }
}

// Answers any dialog that is open, and says what it said. `agree` also confirms a question.
async function dialogs(receipt, agree) {
  let dialog = receipt?.dialog ?? (await page.info()).dialog;
  for (let i = 0; dialog && i < 4; i++) {
    const yes = agree || dialog.type === "alert" || dialog.type === "beforeunload";
    notes.push(`The page showed a ${dialog.type} dialog: "${dialog.message}" (${yes ? "accepted" : "cancelled"}).`);
    if (yes) await page.acceptDialog();
    else await page.dismissDialog();
    await sleep(300);
    dialog = (await page.info()).dialog;
  }
}

// What the element with focus is, through frames of the same origin. Null in a frame of another.
async function kind(ref) {
  await page.focus(ref);
  return page.evaluate(() => {
    let e = document.activeElement;
    while (e && e.tagName === "IFRAME") {
      if (!e.contentDocument) return null;
      e = e.contentDocument.activeElement;
    }
    if (!e || e === e.ownerDocument.body) return null;
    const aria = e.getAttribute("aria-checked") ?? e.getAttribute("aria-pressed");
    // Its name as the page words it, never what stands in it.
    const tidy = (text) => (text ?? "").trim().replace(/\s+/g, " ").slice(0, 100);
    const said = [...(e.labels?.[0]?.childNodes ?? [])]
      .filter((node) => !["SELECT", "INPUT", "TEXTAREA"].includes(node.nodeName))
      .map((node) => node.textContent)
      .join(" ");
    const by = (e.getAttribute("aria-labelledby") ?? "").split(" ").map((id) => e.ownerDocument.getElementById(id)?.textContent ?? "").join(" ");
    const choice = e.type === "radio" || e.type === "checkbox";
    return {
      chosen: tidy(e.selectedOptions?.[0]?.textContent),
      name: tidy(said) || tidy(e.getAttribute("aria-label")) || tidy(by) || tidy(e.placeholder),
      group: choice ? tidy(e.closest("fieldset")?.querySelector("legend")?.textContent) : "",
      otp: e.autocomplete === "one-time-code",
      type: (e.type ?? "").toLowerCase(),
      searches: e.enterKeyHint === "search" && !e.form,
      checked: e.type === "checkbox" || e.type === "radio" ? e.checked : aria === null ? null : aria === "true",
      disabled: e.disabled === true || e.getAttribute("aria-disabled") === "true",
    };
  });
}

const state = async (ref) => {
  try {
    return await kind(ref);
  } catch {
    return null;
  }
};

// The lines of a snapshot that belong to one ref.
function block(snapshot, ref) {
  const lines = snapshot.split("\n");
  const mark = new RegExp(`\\[ref=${ref.slice(1)}[,\\]]`);
  const at = lines.findIndex((line) => mark.test(line));
  if (at < 0) return "";
  const depth = (line) => line.length - line.trimStart().length;
  let end = at + 1;
  while (end < lines.length && depth(lines[end]) > depth(lines[at])) end++;
  return lines.slice(at, end).join("\n");
}

// Whether what is typed into a box is hidden. In a frame of another origin no code can ask, so it
// is tried with a word that means nothing: only a password box does not show it.
async function hidden(ref) {
  const found = await state(ref);
  if (found) return found.type === "password";
  await page.fill(ref, PROBE);
  const shown = block(await full(), ref).includes(PROBE);
  await page.fill(ref, "");
  return !shown;
}

// While `work` runs, no form of this origin can be sent.
async function unsent(work) {
  await page.evaluate(() => {
    const stop = (event) => {
      event.preventDefault();
      event.stopImmediatePropagation();
      window.talariaStopped = true;
    };
    const walk = (doc) => {
      doc.addEventListener("submit", stop, true);
      (window.talariaGuards ??= []).push([doc, stop]);
      for (const frame of doc.querySelectorAll("iframe")) if (frame.contentDocument) walk(frame.contentDocument);
    };
    window.talariaStopped = false;
    walk(document);
  });
  try {
    return await work();
  } finally {
    await sleep(300);
    await dialogs(undefined, false).catch(unlessGone);
    const stopped = await page
      .evaluate(() => {
        for (const [doc, stop] of window.talariaGuards ?? []) doc.removeEventListener("submit", stop, true);
        window.talariaGuards = [];
        return window.talariaStopped === true;
      })
      .catch(() => false);
    if (stopped) notes.push("That would have sent the form, so it was held back. Use next or submit for a button that sends.");
  }
}

// A new tab a click opened becomes the page worked on. The one that opened it stays open: a sign-in
// window reports back to it. Any other is closed, so that they do not pile up.
async function follow(before) {
  await sleep(300);
  const fresh = (await ours()).filter((label) => !before.includes(label));
  if (!fresh.length) return;
  const old = page.label;
  page = task.page(fresh.at(-1));
  opener = old;
  await page.waitForLoadState("load", { timeout: 15000 }).catch(() => {});
  for (const tab of await task.tabs()) {
    // A tab the user opened is theirs.
    if (!tab.label || tab.label === old || tab.label === page.label || tab.openedBy === "unknown") continue;
    await task.page(tab.label).close().catch(() => {});
  }
  notes.push("It opened a new tab, which is the page now.");
}

// Notes, as the next click lands and before the page reacts, whether it opens a list or picks
// from one, and what question the list answers.
const watchClick = () =>
  page.evaluate(() => {
    window.talariaClick = null;
    const tidy = (text) => (text ?? "").trim().replace(/\s+/g, " ").slice(0, 100);
    // What a control is called: never what is shown inside it, which is what was picked.
    const asked = (e) => {
      if (!e) return "";
      const doc = e.ownerDocument;
      const by = (e.getAttribute("aria-labelledby") ?? "").split(" ").filter((id) => id && id !== e.id).map((id) => doc.getElementById(id)).filter((x) => x && !e.contains(x)).map((x) => x.textContent).join(" ");
      let label = tidy(by) || tidy(e.getAttribute("aria-label")) || tidy(e.id && doc.querySelector(`label[for="${CSS.escape(e.id)}"]`)?.textContent);
      for (let at = e, up = 0; !label && at && up < 3; at = at.parentElement, up++) {
        label = tidy(at.querySelector(":scope > label, :scope > legend")?.textContent);
      }
      return label;
    };
    document.addEventListener(
      "click",
      (event) => {
        const target = event.target;
        if (!target?.closest || target.closest("nav,header,footer")) return;
        const option = target.closest('[role=option],[role=menuitem],[role=menuitemradio],[role=treeitem],[role=listbox] li,[role=menu] li,ul[class*=option i] li,ul[class*=dropdown i] li,ul[class*=select i] li');
        if (option) {
          const list = option.closest("[role=listbox],[role=menu],ul");
          const opener = list?.id ? document.querySelector(`[aria-controls="${CSS.escape(list.id)}"],[aria-owns="${CSS.escape(list.id)}"]`) : null;
          window.talariaClick = { type: "option", name: tidy(option.innerText), group: asked(opener) };
          return;
        }
        const opener = target.closest("[aria-haspopup],[aria-expanded],[role=combobox]") ?? (/^\s*(select|choose|please select)\b/i.test(target.innerText ?? "") ? target : null);
        if (opener) window.talariaClick = { type: "opens", name: "", group: asked(opener) };
      },
      { capture: true, once: true },
    );
  });

const clicked = () => page.evaluate(() => window.talariaClick ?? null);

async function act({ ref, act, value }) {
  switch (act) {
    case "fill":
      await page.fill(ref, value);
      return "filled";
    case "type":
      await page.click(ref);
      await page.keyboard.press("ControlOrMeta+a");
      await page.keyboard.type(value, { delay: 30 });
      return "typed";
    case "select":
      await page.selectOption(ref, value);
      return "selected";
    case "check":
    case "uncheck": {
      const want = act === "check";
      const now = await state(ref);
      if (now?.checked === want) return `already ${want ? "ticked" : "unticked"}`;
      await unsent(async () => {
        try {
          await page.click(ref);
        } catch {
          await page.press(ref, "Space");
        }
      });
      const then = await state(ref);
      if (then?.checked === undefined || then?.checked === null) return "clicked once. In this frame its state cannot be read: a box that was unticked is now ticked, so go on unless the page complains";
      if (then.checked !== want) throw new Error(`it is still ${then.checked ? "ticked" : "unticked"}`);
      return want ? "ticked" : "unticked";
    }
    case "click": {
      const before = await labels();
      await unsent(async () => dialogs(await page.click(ref), false)).catch(unlessGone);
      await follow(before);
      return "clicked";
    }
    case "upload":
      try {
        await page.setInputFiles(ref, [CFG.resume]);
      } catch {
        const chooser = page.waitForFileChooser({ timeout: 5000 });
        chooser.catch(() => {});
        await page.click(ref);
        await (await chooser).setFiles([CFG.resume]);
      }
      await dialogs(undefined, false);
      return "uploaded";
    case "press":
      await unsent(() => page.press(ref, value));
      return "pressed";
    case "scroll":
      await page.mouse.move(400, 300);
      await page.mouse.wheel(0, Number(value) || 600);
      return "scrolled";
    default:
      throw new Error(`there is no act called ${act}`);
  }
}

// One authorised click. Another way is tried only when the one before surely did not click.
async function press(ref) {
  const before = await labels();
  let receipt;
  try {
    receipt = await page.click(ref, { timeout: 5000 });
  } catch (error) {
    // It closed under the click, which was therefore made.
    if (await fallBack()) return;
    if (!/intercept|not visible|not stable|not enabled|timed out|outside|obscur/i.test(error.message)) throw error;
    try {
      receipt = await page.click(ref, { force: true, timeout: 5000 });
    } catch {
      receipt = await page.press(ref, "Enter");
    }
  }
  await sleep(700);
  await dialogs(receipt, true).catch(unlessGone);
  await follow(before);
  await fallBack();
}

// The words of the page and of its frames of the same origin, and what the snapshot leaves out of
// form fields.
const read = () =>
  page.evaluate(() => {
    const docs = [];
    const walk = (doc) => {
      docs.push(doc);
      for (const frame of doc.querySelectorAll("iframe")) if (frame.contentDocument) walk(frame.contentDocument);
    };
    walk(document);
    const tidy = (text) => (text ?? "").trim().replace(/\s+/g, " ").slice(0, 100);
    const fields = [];
    let password = false;
    let file = false;
    for (const doc of docs) {
      for (const e of doc.querySelectorAll("input,select,textarea")) {
        if (["hidden", "submit", "button", "image", "reset"].includes(e.type)) continue;
        // Fields of a part not shown yet would only mislead. A styled box or a file field is often
        // hidden itself behind its label.
        const seen = (x) => x?.getClientRects().length > 0;
        if (e.type !== "file" && !seen(e) && !seen(e.labels?.[0])) continue;
        password ||= e.type === "password";
        file ||= e.type === "file";
        const said = [];
        if (e.required || e.getAttribute("aria-required") === "true") said.push("required");
        if (e.type === "checkbox" || e.type === "radio") said.push(e.checked ? "ticked" : "not ticked");
        if (e.tagName === "SELECT") said.push("options: " + [...e.options].slice(0, 80).map((o) => o.label).join(" | "));
        else if (!["text", "checkbox", "radio", "textarea"].includes(e.type)) said.push(e.type);
        if (e.value && e.willValidate && !e.validity.valid) said.push("refused by the page: " + e.validationMessage);
        if (e.disabled) said.push("disabled");
        if (!said.length) continue;
        // A label around its control also holds the control's words, such as a list's options.
        const label = [...(e.labels?.[0]?.childNodes ?? [])]
          .filter((node) => !["SELECT", "INPUT", "TEXTAREA"].includes(node.nodeName))
          .map((node) => node.textContent)
          .join(" ")
          .trim();
        const name = label || e.getAttribute("aria-label") || e.placeholder || e.name || e.id;
        const group = e.type === "radio" || e.type === "checkbox" ? tidy(e.closest("fieldset")?.querySelector("legend")?.innerText) : "";
        fields.push(`${group ? group + " / " : ""}${tidy(name) || "(no label)"}: ${said.join(", ")}`);
      }
    }
    const main = [...document.querySelectorAll("main,[role=main],article")].map((e) => e.innerText).sort((a, b) => b.length - a.length)[0];
    const body = docs.map((doc) => doc.body?.innerText ?? "").join("\n");
    const inner = docs.slice(1).map((doc) => doc.body?.innerText ?? "").join("\n");
    return { text: body.slice(0, 100000), main: ((main?.length > 300 ? main + "\n" + inner : body)).slice(0, 40000), fields: fields.slice(0, 80), password, file };
  });

// The words of the posting without what surrounds it: menus, lists of links such as languages or
// other jobs, and blocks headed as something else. Hidden for the reading only, then put back.
const tidied = () =>
  page.evaluate(() => {
    const roots = [...document.querySelectorAll("main,[role=main],article")].sort((a, b) => b.innerText.length - a.innerText.length);
    const root = roots[0]?.innerText.length > 300 ? roots[0] : document.body;
    const hidden = [];
    const hide = (e) => {
      if (!e || e === root || e.contains(root)) return;
      hidden.push([e, e.style.cssText]);
      e.style.setProperty("display", "none", "important");
    };
    const inside = (selector) => [...root.querySelectorAll(selector)];
    inside("nav,aside,footer,select,[role=navigation],[role=menu],[role=menubar],[role=contentinfo],[role=complementary],[role=banner]").forEach(hide);
    inside("header").filter((e) => !e.querySelector("h1")).forEach(hide);
    for (const list of inside("ul,ol")) {
      const length = list.innerText.trim().length;
      const linked = [...list.querySelectorAll("a,button")].reduce((sum, a) => sum + a.innerText.trim().length, 0);
      if (list.children.length >= 5 && length && linked / length > 0.7) hide(list);
    }
    const OTHER = /^(similar (jobs|roles)|more jobs|other (jobs|openings)|people also viewed|related jobs|recommended|jobs you may|premium|try premium|unlock|explore|languages?$|get notified|set (a )?job alert|sign in to|join to)/i;
    for (const heading of inside("h2,h3,h4,h5,strong")) {
      if (!OTHER.test(heading.innerText.trim())) continue;
      const block = heading.closest("section,aside,div");
      hide(block && block !== root && block.innerText.length < root.innerText.length / 2 ? block : heading);
    }
    const text = root.innerText;
    for (const [e, style] of hidden.reverse()) e.style.cssText = style;
    return text.slice(0, 40000);
  });

// The page's JobPosting data, with its description as plain lines.
const posted = () =>
  page.evaluate(() => {
    for (const script of document.querySelectorAll('script[type="application/ld+json"]')) {
      try {
        const queue = [JSON.parse(script.textContent)];
        while (queue.length) {
          const item = queue.shift();
          if (Array.isArray(item)) queue.push(...item);
          else if (item && typeof item === "object") {
            if ([].concat(item["@type"]).includes("JobPosting")) {
              const html = String(item.description ?? "").replace(/<(br|\/p|\/li|\/h\d|\/div)[^>]*>/gi, "$&\n");
              const text = new DOMParser().parseFromString(html, "text/html").body.textContent;
              return { ...item, description: text.slice(0, 30000) };
            }
            if (item["@graph"]) queue.push(item["@graph"]);
          }
        }
      } catch {}
    }
    return null;
  });

// Opens what a posting folds away, such as "see more": only in its main part, one press at a
// time, and never anything inside a link or a form or that submits one. Should the address change
// all the same, it goes back and presses nothing more there.
const foldPress = () =>
  page.evaluate(() => {
    const root = document.querySelector("main,[role=main],article") ?? document.body;
    for (const fold of root.querySelectorAll("details")) fold.open = true;
    const MORE = /^(…|\.\.\.)?\s*((see|show|read|view) more( (details|description))?|more)\s*(…|\.\.\.)?$/i;
    const pressed = (window.talariaFolds ??= new WeakSet());
    for (const e of root.querySelectorAll("button,[role=button],span[aria-expanded]")) {
      if (pressed.has(e) || !MORE.test((e.innerText || e.getAttribute("aria-label") || "").trim())) continue;
      // A button with a form, its own or one it names, may send it.
      if (e.form || e.closest("a,area,form,nav,header,footer,aside")) continue;
      pressed.add(e);
      e.click();
      return true;
    }
    return false;
  });

async function unfold() {
  const was = await page.url();
  for (let opened = 0; opened < 6; opened++) {
    let pressed = false;
    await unsent(async () => {
      pressed = await foldPress();
    });
    if (!pressed) return;
    if ((await page.url()) !== was) {
      await page.evaluate(() => history.back()).catch(() => {});
      await sleep(500);
      if ((await page.url()) !== was) await page.goto(was, { timeout: 30000 }).catch(() => {});
      notes.push("A fold led elsewhere, so no more were opened.");
      return;
    }
  }
}

async function picture(path) {
  const size = (await page.cdp("Page.getLayoutMetrics")).cssContentSize;
  const ratio = await page.evaluate(() => devicePixelRatio);
  const clip = { x: 0, y: 0, width: size.width, height: Math.min(size.height, 6000), scale: 1 / ratio };
  const shot = await page.cdp("Page.captureScreenshot", { format: "webp", quality: 60, captureBeyondViewport: true, clip });
  fs.writeFileSync(path, Buffer.from(shot.data, "base64"));
}

// What shows of the page, small: a picture to watch by.
async function glance(path) {
  const view = (await page.cdp("Page.getLayoutMetrics")).cssVisualViewport;
  const ratio = await page.evaluate(() => devicePixelRatio);
  const clip = { x: view.pageX, y: view.pageY, width: view.clientWidth, height: view.clientHeight, scale: Math.min(1, 1000 / view.clientWidth) / ratio };
  const shot = await page.cdp("Page.captureScreenshot", { format: "webp", quality: 50, clip });
  fs.writeFileSync(path, Buffer.from(shot.data, "base64"));
}

// On a page just got to, away from the site the job's link names, what it folds away is opened.
// `from` is the address left behind: under the same one, the session may be at work here.
async function unfoldAway(from) {
  if (!CFG.unfold) return;
  await settle();
  const url = await page.url();
  if (url === from || new URL(url).host.replace(/^www\./, "") === CFG.unfold) return;
  await unfold().catch(unlessGone);
}

// The page as it is now, also when it closes while it is being read.
async function result() {
  try {
    return await seen();
  } catch (error) {
    if (!(await fallBack())) throw error;
    return seen();
  }
}

// The snapshot comes last: a raw command before it would spoil its refs.
async function seen() {
  await settle();
  const data = await read().catch(() => ({ text: "", main: "", fields: [] }));
  // What a posting is read from; a `do` only fills, and needs none of it.
  if (["read", "look", "press"].includes(CFG.cmd)) {
    data.clean = await tidied().catch(() => "");
    data.data = await posted().catch(() => null);
  }
  let pictured = false;
  if (CFG.picture) {
    try {
      await picture(CFG.picture);
      pictured = true;
    } catch (error) {
      notes.push("No picture could be taken: " + first(error));
    }
  }
  let glanced = false;
  if (CFG.glance) {
    glanced = await glance(CFG.glance).then(() => true, () => false);
  }
  const snapshot = await full();
  return { glanced, done, ok: true, page: page.label, opener, tabs: await ours(), url: await page.url(), title: await page.title(), snapshot, pictured, notes, ...data };
}

async function open() {
  try {
    await page.goto(CFG.link, { timeout: 30000 });
  } catch (error) {
    notes.push("Opening the link did not finish: " + first(error));
  }
}

async function round() {
  const entry = (await listTaskSpaces()).find((space) => space.name === CFG.space);
  if (entry && entry.ownership !== "agent") return { ok: false, kind: "user" };
  if (!entry && !CFG.create) return { ok: false, kind: "gone" };
  task = entry ? await useTaskSpace(CFG.space) : await createTaskSpace(CFG.space);
  if (CFG.cmd === "close") {
    await task.finish({ keep: [] });
    return { ok: true };
  }
  const open_ = await ours();
  const label = [CFG.page, CFG.opener].find((l) => open_.includes(l)) ?? open_.at(-1);
  page = label ? task.page(label) : await task.newPage();
  opener = label === CFG.opener ? null : CFG.opener;
  const closed = Boolean(CFG.page) && !open_.includes(CFG.page);
  if (closed) notes.push("The page it was on has closed. This is another one: use its refs.");
  // A window can open after the round that made it open has ended.
  const was = page.label;
  const late = CFG.page && CFG.known?.length ? open_.filter((l) => l !== was && !CFG.known.includes(l)) : [];
  if (late.length) await follow(CFG.known);
  // What was asked for was meant for a page that is no more, or no longer in front.
  const moved = closed || page.label !== was;
  const refused = moved && ["press", "do", "type_login"].includes(CFG.cmd);

  // Before any navigation or click: these last for this round only.
  for (const name of ["geolocation", "notifications", "camera", "microphone"]) {
    await page.cdp("Browser.setPermission", { permission: { name }, setting: "denied" }).catch(() => {});
  }
  await dialogs(undefined, false);
  if (CFG.window) {
    const { targetInfo } = await page.cdp("Target.getTargetInfo");
    const { windowId } = await task.cdp("Browser.getWindowForTarget", { targetId: targetInfo.targetId });
    await task.cdp("Browser.setWindowBounds", { windowId, bounds: CFG.window });
  }
  if (CFG.cmd === "show") {
    const { targetInfo } = await page.cdp("Target.getTargetInfo");
    await task.cdp("Target.activateTarget", { targetId: targetInfo.targetId });
    return { ok: true };
  }

  // Refs given out before stay with their elements, once there is a snapshot again.
  await full().catch(() => {});

  if (CFG.cmd === "read") {
    await open();
    if (empty(await settle())) {
      await page.reload({ timeout: 30000 }).catch(() => {});
      await settle();
    }
    await unfold().catch(unlessGone);
    return result();
  }
  // A sign-in window that is still blank is left to the site: only the job's own page is sent to it.
  if (CFG.restart || (CFG.link && !opener && /^(about:blank|chrome:\/\/new)/.test(await page.url()))) await open();
  if (CFG.restart) await unfoldAway(null);
  if (refused) return { ...(await result()), refused: `Nothing was done: ${closed ? "the page it was meant for has closed" : "a new tab has opened since"}.` };

  if (CFG.cmd === "do") {
    // Enter sends a form from a text box, but for one that says it searches and is in no form.
    for (const { ref } of CFG.actions.filter((a) => a.searches)) {
      if (!(await state(ref))?.searches) return { ...(await result()), refused: `Nothing was done: Enter in ${ref} may send the form. Use next or submit for the button that moves on. To pick from a list, click the option.` };
    }
    for (const [i, action] of CFG.actions.entries()) {
      const was = page.label;
      let failed = false;
      let about = ["fill", "type", "select", "check", "uncheck"].includes(action.act) ? await state(action.ref) : null;
      if (action.act === "click") await watchClick().catch(() => {});
      try {
        notes.push(`${i + 1}. ${action.act} ${action.ref}: ${await act(action)}`);
        if (action.act === "click") about = await clicked().catch(() => null);
        if (action.act === "select") about = { ...about, chosen: (await state(action.ref))?.chosen };
        if (!(await fallBack())) await full();
      } catch (error) {
        notes.push(`${i + 1}. ${action.act} ${action.ref}: failed: ${first(error)}`);
        failed = true;
      }
      done.push({ ok: !failed, name: about?.name ?? "", group: about?.group ?? "", kind: about?.otp ? "one-time" : (about?.type ?? ""), chosen: action.act === "select" ? (about?.chosen ?? "") : "" });
      // The refs of the rest are those of the page before.
      if (failed || page.label !== was) {
        const left = CFG.actions.length - i - 1;
        if (left) notes.push(`The ${left} after it were not done.`);
        break;
      }
    }
  }
  if (CFG.cmd === "press") {
    if (!block(await full(), CFG.ref)) return { ...(await result()), refused: "That button is gone. Run page and use its refs." };
    const found = await state(CFG.ref);
    if (found?.disabled) return { ...(await result()), refused: "That button is disabled. The page wants something first." };
    const before = words(await full());
    const from = await page.url();
    await press(CFG.ref);
    await settle();
    if (words(await full()) === before) notes.push("The page did not change. Read it for a message about what is missing.");
    await unfoldAway(from);
  }
  if (CFG.cmd === "type_login") {
    // Every box is checked before anything is typed.
    for (const box of CFG.boxes) {
      if ((await hidden(box.ref)) !== box.secret) {
        const is = box.secret ? "is not a password box" : "is a password box";
        return { ...(await result()), refused: `${box.ref} ${is}, so nothing was typed.` };
      }
      await full();
    }
    for (const box of CFG.boxes) {
      await page.fill(box.ref, box.value);
      await full();
    }
  }
  return result();
}

try {
  out(await round());
} catch (error) {
  out({ ok: false, kind: "error", error: first(error) });
}
clearInterval(watch);
