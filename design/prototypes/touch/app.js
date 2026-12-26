const D = window.TALARIA, $ = (s, r = document) => r.querySelector(s);
const ic = (n) => `<svg viewBox="0 0 24 24">${ICONS[n]}</svg>`;
const MOD = { home: ['Home', 'home'], mail: ['Mail', 'mail'], apply: ['Auto Apply', 'apply'], money: ['Transactions', 'money'] };
const NEW = { mail: ['Write', 'Write a mail'], apply: ['Find a role', 'Find a role'], money: ['Add', 'Add a payment'] };
const amt = (n) => n.toLocaleString('en-GB', { minimumFractionDigits: 2 });
const tile = (m) => `<span class="tile" style="background:var(--t-${m})">${ic(m)}</span>`;
const buzz = (ms = 8) => navigator.vibrate?.(ms);
const EASE = 'cubic-bezier(.25,.8,.25,1)';
let place = 'home', filter = 'All', gone = new Set(), read = new Set(), drafts = {}, tone = {}, scrolls = {};
let cards = new URLSearchParams(location.search).get('lists') === 'cards';
const CATS = D.budget.byCategory.map((c) => c[0]);

/* ---------- items ---------- */
const find = (id) => id[0] === 'm' ? D.mail.find((x) => x.id === id) : id[0] === 'a' ? D.applications.find((x) => x.id === id) : D.transactions.find((x) => x.id === id);
const modOf = (id) => ({ m: 'mail', a: 'apply', t: 'money' })[id[0]];
const waiting = () => D.attention.filter((a) => !gone.has(a.ref));
const unread = (m) => m.unread && !read.has(m.id) && !gone.has(m.id);
function row(id, { wait, plain } = {}) {
  const x = find(id), m = modOf(id);
  const [t, s, meta] = m === 'mail' ? [x.from, x.subject, x.at] : m === 'apply' ? [x.role, `${x.company}, ${x.place}`, x.at] : [x.payee, `${x.category ?? 'No category yet'} · ${x.at}`, amt(x.amount)];
  if (wait) return `<div class="row p" data-open="${id}" data-list="wait"><span class="lead">${tile(m)}</span><span class="tx"><b>${wait.title}</b><span>${wait.subject}</span></span><button class="btn sm b ${wait.first ? 'pri' : ''}" data-open="${id}" data-list="wait">${wait.action === 'Categorise' ? 'File' : wait.action}</button></div>`;
  return `<button class="row p ${m === 'mail' && unread(x) ? 'un' : ''}" data-open="${id}"><span class="lead">${m === 'mail' && !plain ? (unread(x) ? '<i class="dot"></i>' : '') : tile(m)}</span><span class="tx"><b>${t}</b><span>${s}</span></span><span class="meta ${m === 'money' ? 'amt' : ''}">${meta}</span></button>`;
}
const list = (rows) => `<div class="list">${rows.join('')}</div>`;
const hills = () => `<svg viewBox="0 0 390 150" preserveAspectRatio="none"><rect width="390" height="150" style="fill:var(--sky2);opacity:.5"/><path d="M0 128Q90 120 170 96T300 62T390 58V150H0Z" style="fill:var(--k1)"/><path d="M0 136Q110 132 210 108T390 84V150H0Z" style="fill:var(--k2)"/><path d="M0 146Q140 142 240 124T390 110V150H0Z" style="fill:var(--k3)"/></svg>`;
const top_ = (t, s) => `<div class="top">${hills()}<h1>${t}</h1><p>${s}</p></div>`;
const chips = (all) => `<div class="chips">${all.map((f) => `<button class="chip ${f === filter ? 'on' : ''}" data-filter="${f}">${f}</button>`).join('')}</div>`;

const PAGES = {
  home() {
    const w = waiting(), fresh = D.mail.filter(unread);
    return top_(D.now.label, w.length ? `${w.length} waiting for you` : 'All clear. Nothing needs you today.')
      + (w.length ? `<div class="card">${w.map((a, i) => row(a.ref, { wait: { ...a, first: !i } })).join('')}</div>` : '')
      + `<div class="figs"><button class="b" data-go="mail"><b>${fresh.length}</b><span>unread mail</span></button><button class="b" data-go="apply"><b>12</b><span>applied</span></button><button class="b" data-go="money"><b>${amt(D.budget.spent)}</b><span>spent</span></button></div>`
      + `<section><h2>New mail<button data-go="mail">Show all</button></h2>${list(fresh.map((m) => row(m.id)))}</section>`
      + `<section><h2>Activity</h2>${list(['t2', 'a6', 'a2', 't3'].map((id) => row(id)))}</section>`;
  },
  mail() {
    const all = D.mail.filter((m) => !gone.has(m.id)), u = all.filter(unread);
    return top_('Mail', `${u.length} unread`) + chips(['All', 'Unread']) + list(u.map((m) => row(m.id)))
      + (filter === 'All' ? `<section><h2>Earlier</h2>${list(all.filter((m) => !unread(m)).map((m) => row(m.id)))}</section>` : '');
  },
  apply() {
    const st = ['Needs approval', 'Interview', 'In review', 'Applied'];
    return top_('Auto Apply', '12 sent') + chips(['All', ...st]) + st.filter((s) => filter === 'All' || s === filter).map((s) => {
      const r = D.applications.filter((a) => a.status === s && !gone.has(a.id));
      return r.length ? `<section style="margin-top:6px"><h2>${s}</h2>${list(r.map((a) => row(a.id)))}</section>` : '';
    }).join('');
  },
  money() {
    const b = D.budget;
    return top_('Transactions', b.month) + `<div class="budget"><b>${amt(b.spent)}</b><span>of ${amt(b.limit)}, ${amt(b.limit - b.spent)} left</span><div class="meter"><i style="width:${b.spent / b.limit * 100}%"></i></div></div><div style="height:10px"></div>`
      + chips(['All', ...CATS]) + list(D.transactions.filter((t) => filter === 'All' || t.category === filter).map((t) => row(t.id)));
  },
};
const scroller = $('#scroll');
function draw() {
  document.body.classList.toggle('cards', cards);
  $('#app').classList.toggle('mod', place !== 'home');
  scroller.innerHTML = PAGES[place]();
  $('#bartitle').textContent = place === 'home' ? 'Today' : MOD[place][0];
  $('#search').innerHTML = ic('search');
  $('#fab').innerHTML = `${ic('plus')}${NEW[place]?.[0] ?? 'New'}`;
  $('#proto').textContent = `Lists: ${cards ? 'cards' : 'flat'}`;
  $('#tabs').innerHTML = [...Object.entries(MOD), ['more', ['More', 'more']]].map(([id, [n, i]]) =>
    `<button data-go="${id}" class="${id === place ? 'on' : ''}"><i>${ic(i)}${id === 'home' && waiting().length ? `<em>${waiting().length}</em>` : ''}</i>${n}</button>`).join('');
}
function go(p) {
  if (p === 'more') return moreMenu();
  if (p === place) return scroller.scrollTo({ top: 0, behavior: 'smooth' });
  const fromHome = place === 'home';
  scrolls[place] = scroller.scrollTop; place = p; filter = 'All';
  draw(); scroller.scrollTop = scrolls[p] ?? 0; onScroll(true);
  scroller.classList.remove('enter'); void scroller.offsetWidth; scroller.classList.add('enter');
  if (fromHome && !layers.length) history.pushState({}, '');
}
let last = 0;
function onScroll(reset) {
  const y = scroller.scrollTop;
  $('#bar').classList.toggle('on', y > 44);
  if (reset === true || y < 20) $('#fab').classList.remove('away');
  else if (Math.abs(y - last) < 12) return;
  else $('#fab').classList.toggle('away', y > last);
  last = y;
}
scroller.addEventListener('scroll', onScroll, { passive: true });

/* ---------- layers ---------- */
const layers = [];
function push(layer) { layers.push(layer); history.pushState({}, ''); }
let quiet = 0;
/** Closing from the page also takes back the history entry that Back would have used. */
function dismiss(layer, v) {
  const at = layers.indexOf(layer); if (at < 0) return;
  layers.splice(at, 1); layer.leave(v); quiet++; history.back();
}
addEventListener('popstate', () => {
  if (quiet) { quiet--; return; }
  const l = layers.pop();
  if (l) l.leave(); else if (place !== 'home') { place = 'home'; filter = 'All'; draw(); scroller.scrollTop = scrolls.home ?? 0; onScroll(true); }
});

function sheet(html, { label = '', pager } = {}) {
  const scrim = document.createElement('div'), el = document.createElement('div');
  scrim.className = 'scrim'; el.className = 'sheet'; el.setAttribute('role', 'dialog'); el.ariaLabel = label;
  el.innerHTML = `<div class="grab"></div>${html}`;
  $('#layers').append(scrim, el);
  let y = 0;
  const h = () => el.offsetHeight;
  const put = (to, ms = 0) => {
    y = to;
    el.style.transition = ms ? `transform ${ms}ms ${EASE}` : 'none'; scrim.style.transition = ms ? `opacity ${ms}ms` : 'none';
    el.style.transform = `translateY(${to}px)`; scrim.style.opacity = Math.max(0, 1 - to / h());
  };
  put(h()); void el.offsetWidth; put(0, 280);
  const layer = { el, leave(v = 0) {
    document.activeElement?.blur();
    const ms = v > 0 ? Math.min(260, Math.max(120, (h() - y) / v)) : 220;
    put(h() + 20, ms); el.style.pointerEvents = scrim.style.pointerEvents = 'none';
    setTimeout(() => { el.remove(); scrim.remove(); }, ms);
  } };
  scrim.onclick = () => dismiss(layer);
  drag(el, layer, put, h, pager);
  push(layer);
  return layer;
}
/** One finger: down closes (from the content only when it is at its top), sideways pages. */
function drag(el, layer, put, h, pager) {
  let s = null;
  el.addEventListener('touchstart', (e) => {
    if (e.touches.length > 1) { s = null; return; }
    const t = e.touches[0], page = e.target.closest('.page');
    s = { x: t.clientX, y: t.clientY, page, mode: null, trail: [], typing: document.activeElement === e.target && e.target.matches('.in') };
  }, { passive: true });
  el.addEventListener('touchmove', (e) => {
    if (!s) return;
    const t = e.touches[0]; let dx = t.clientX - s.x, dy = t.clientY - s.y;
    if (!s.mode) {
      if (Math.hypot(dx, dy) < 6) return;
      if (Math.abs(dx) > Math.abs(dy) * 1.2) s.mode = pager && !s.typing && s.page ? 'x' : 'no';
      else s.mode = !s.typing && dy > 0 && (!s.page || s.page.scrollTop <= 0) ? 'y' : 'no';
      s.x = t.clientX; s.y = t.clientY; dx = dy = 0;
      if (s.mode === 'x') pager.start();
    }
    if (s.mode === 'no') return;
    if (e.cancelable) e.preventDefault();
    const d = s.mode === 'y' ? dy : dx;
    s.trail.push([e.timeStamp, d]); while (s.trail.length > 2 && e.timeStamp - s.trail[0][0] > 90) s.trail.shift();
    s.d = d;
    if (s.mode === 'y') { put(d > 0 ? d : 0); const far = d > h() * .35; if (far !== s.far) { if (far) buzz(6); s.far = far; } }
    else pager.move(d);
  }, { passive: false });
  const end = (e) => {
    if (!s?.mode || s.mode === 'no') { s = null; return; }
    const a = s.trail[0], b = s.trail.at(-1), stale = e.timeStamp - (b?.[0] ?? 0) > 100;
    const v = !a || stale || b[0] === a[0] ? 0 : (b[1] - a[1]) / (b[0] - a[0]);
    const cancelled = e.type === 'touchcancel';
    if (s.mode === 'y') { if (!cancelled && (v > .5 || (s.d > h() * .35 && v > -.2))) dismiss(layer, v); else put(0, 240); }
    else pager.end(cancelled ? 0 : s.d, cancelled ? 0 : v);
    s = null;
  };
  el.addEventListener('touchend', end); el.addEventListener('touchcancel', end);
}

/* ---------- an item ---------- */
const TONES = { Brief: (d) => d.split('\n\n').slice(0, 2).join('\n\n'), Neutral: (d) => d, Warm: (d) => d.replace(/\n\n(?=[^\n]*$)/, '\n\nIt was lovely to hear from you.\n\n') };
function body(id) {
  const x = find(id), m = modOf(id);
  if (m === 'mail') {
    const tn = tone[id] ?? 'Neutral';
    return `<h2>${x.subject}</h2><p class="sub">${x.from} · ${x.at}</p>${x.body.map((p) => `<p>${p}</p>`).join('')}`
      + (x.draft ? `<div><label class="lab">Suggested reply. Edit anything.</label><div class="seg" style="margin-bottom:10px">${Object.keys(TONES).map((k) => `<button class="${k === tn ? 'on' : ''}" data-tone="${k}">${k}</button>`).join('')}</div><textarea class="in" data-draft="${id}">${drafts[id] ?? TONES[tn](x.draft)}</textarea></div>` : '');
  }
  if (m === 'apply') return `<h2>${x.role} at ${x.company}</h2><p class="sub">${x.place} · ${x.status}, ${x.at}</p>` + (x.match
    ? `<div><span class="lab">Why it matches</span>${x.match.map((f) => `<div class="fact">${ic('check')}<span>${f}</span></div>`).join('')}</div><div><label class="lab">Cover note</label><textarea class="in" data-draft="${id}">${drafts[id] ?? x.note}</textarea></div>`
    : '<p>Nothing for you to do.</p>');
  return `<h2>${x.payee}</h2><p class="sub">Paid ${x.at}</p><p class="big">${amt(x.amount)}</p><div><span class="lab">${x.category ? 'Category' : 'Choose a category'}</span><div class="chips wrap">${CATS.map((c) => `<button class="chip b ${c === x.category ? 'on' : ''}" data-cat="${c}">${c}</button>`).join('')}</div></div>`;
}
function acts(id) {
  const x = find(id), m = modOf(id);
  if (m === 'mail') return [x.draft ? ['Send reply', 'Reply sent.'] : ['Reply', null], ['Archive', 'Mail archived.']];
  if (m === 'apply' && x.match) return [['Approve and send', `Sent to ${x.company}.`], ['Skip', 'Role skipped.']];
  if (m === 'money' && !x.category) return [[`File as ${x.suggest}`, `Filed as ${x.suggest}.`]];
  return [['Done', '']];
}
function openItem(id, from) {
  const names = from === 'wait' ? waiting().map((w) => w.ref) : [...scroller.querySelectorAll(`button.row[data-open]`)].map((r) => r.dataset.open).filter((x, i, a) => modOf(x) === modOf(id) && a.indexOf(x) === i);
  let keys = names.includes(id) ? names : [id], at = keys.indexOf(id), side = [], layer;
  const w = () => $('.pages', layer.el).offsetWidth;
  const main = () => $('.page:not(.side)', layer.el);
  const chrome = () => {
    const k = keys[at];
    $('.sh', layer.el).innerHTML = `${tile(modOf(k))}<b>${MOD[modOf(k)][0]}</b><span class="pos">${keys.length > 1 ? `${at + 1} of ${keys.length}` : ''}</span><button class="ic" data-close aria-label="Close">${ic('close')}</button>`;
    $('.foot', layer.el).innerHTML = acts(k).map(([l], i) => `<button class="btn b ${i ? '' : 'pri'}" data-act="${i}">${l}</button>`).join('');
  };
  /** Change what is shown, letting the sheet settle to its new height. */
  const swap = (change) => {
    const el = layer.el, was = el.offsetHeight;
    change(); chrome();
    const now = el.offsetHeight;
    if (Math.abs(now - was) > 2) el.animate([{ height: `${was}px` }, { height: `${now}px` }], { duration: 220, easing: EASE });
  };
  const track = (x, ms) => [main(), ...side.map((s) => s.el)].forEach((p, i) => {
    p.style.transition = ms ? `transform ${ms}ms ${EASE}` : 'none'; p.style.transform = `translateX(${x + (i ? side[i - 1].by * w() : 0)}px)`;
  });
  const pager = {
    start() {
      document.activeElement?.blur();
      side = [-1, 1].filter((by) => keys[at + by]).map((by) => {
        const el = document.createElement('div'); el.className = 'page side'; el.innerHTML = body(keys[at + by]); $('.pages', layer.el).append(el); return { by, el };
      });
      track(0);
    },
    move(d) { track(keys[at - Math.sign(d)] ? d : d * .25); },
    end(d, v) {
      const by = -Math.sign(d), yes = keys[at + by] && (Math.abs(d) > w() * .35 || (Math.abs(v) > .4 && Math.sign(v) === Math.sign(d)));
      track(yes ? -by * w() : 0, 220); if (yes) buzz(6);
      const old = side; side = [];
      layer.el.style.pointerEvents = 'none';
      setTimeout(() => {
        old.forEach((s) => s.el.remove()); layer.el.style.pointerEvents = '';
        main().style.transform = '';
        if (yes) swap(() => { at += by; main().innerHTML = body(keys[at]); main().scrollTop = 0; read.add(keys[at]); });
      }, 220);
    },
  };
  layer = sheet(`<div class="sh"></div><div class="pages"><div class="page">${body(id)}</div></div><div class="foot"></div>`, { label: 'Item', pager });
  chrome(); read.add(id);
  const leave = layer.leave; layer.leave = (v) => { leave(v); draw(); };
  layer.el.addEventListener('input', (e) => { if (e.target.dataset.draft) drafts[e.target.dataset.draft] = e.target.value; });
  layer.el.addEventListener('click', (e) => {
    const b = e.target.closest('button'); if (!b) return;
    const k = keys[at];
    if ('close' in b.dataset) return dismiss(layer);
    if (b.dataset.tone) { tone[k] = b.dataset.tone; delete drafts[k]; swap(() => { const y = main().scrollTop; main().innerHTML = body(k); main().scrollTop = y; }); return; }
    const said = b.dataset.cat ? `Filed as ${b.dataset.cat}.` : b.dataset.act ? acts(k)[b.dataset.act][1] : undefined;
    if (said === undefined || said === null) return;
    if (!said) return dismiss(layer);
    buzz(12); gone.add(k); const x = find(k), was = x.category; if (modOf(k) === 'money') x.category = b.dataset.cat ?? x.suggest;
    keys = keys.filter((q) => q !== k);
    toast(said, () => { gone.delete(k); if (modOf(k) === 'money') x.category = was; draw(); });
    if (!keys.length) return dismiss(layer);
    at = Math.min(at, keys.length - 1);
    const p = main();
    p.animate([{ opacity: 1, transform: 'none' }, { opacity: 0, transform: 'translateX(-40px)' }], { duration: 110 }).onfinish = () => {
      swap(() => { p.innerHTML = body(keys[at]); p.scrollTop = 0; });
      p.animate([{ opacity: 0, transform: 'translateX(40px)' }, { opacity: 1, transform: 'none' }], { duration: 180, easing: EASE });
    };
  });
}

/* ---------- menus, forms, search, settings ---------- */
function menu(label, rows) {
  const l = sheet(`<div class="menu">${rows.map(([n, i], k) => `<button class="row p" data-k="${k}"><span class="lead">${ic(i)}</span>${n}</button>`).join('')}</div>`, { label });
  l.el.addEventListener('click', (e) => { const b = e.target.closest('[data-k]'); if (b) { dismiss(l); setTimeout(rows[b.dataset.k][2], 60); } });
}
const dark = () => document.documentElement.dataset.theme === 'dark';
const theme = () => { document.documentElement.dataset.theme = dark() ? 'light' : 'dark'; };
const moreMenu = () => menu('More', [[dark() ? 'Light mode' : 'Dark mode', dark() ? 'sun' : 'moon', theme], ['Settings', 'gear', settings]]);
const FORMS = { mail: [['To'], ['Subject'], ['Message', 1]], apply: [['What role are you looking for?', 1]], money: [['Paid to'], ['Amount', 0, 'decimal']] };
function form(m) {
  const l = sheet(`<div class="sh">${tile(m)}<b class="pos" style="color:inherit;font-size:inherit">${NEW[m][1]}</b><button class="ic" data-close>${ic('close')}</button></div><div class="pages"><div class="page">${FORMS[m].map(([n, area, mode]) => `<div><label class="lab">${n}</label>${area ? '<textarea class="in" rows="3"></textarea>' : `<input class="in" inputmode="${mode ?? 'text'}">`}</div>`).join('')}</div></div><div class="foot"><button class="btn pri b" data-ok>${m === 'mail' ? 'Send' : m === 'apply' ? 'Start looking' : 'Add payment'}</button></div>`, { label: NEW[m][1] });
  setTimeout(() => $('.in', l.el)?.focus({ preventScroll: true }), 290);
  l.el.addEventListener('click', (e) => { if (e.target.closest('[data-close]')) dismiss(l); if (e.target.closest('[data-ok]')) { buzz(12); dismiss(l); toast('Done. (Only a prototype, nothing was saved.)'); } });
}
function full(html, kind) {
  const el = document.createElement('div'); el.className = 'full'; el.innerHTML = html; $('#layers').append(el);
  const away = kind === 'slide' ? { transform: 'translateX(100%)' } : { opacity: 0, transform: 'translateY(12px)' };
  const on = { opacity: 1, transform: 'none' };
  el.animate([away, on], { duration: kind === 'slide' ? 280 : 180, easing: EASE });
  if (kind === 'slide') $('#app').style.transform = 'translateX(-25%)';
  const l = { el, leave() { document.activeElement?.blur(); if (kind === 'slide') $('#app').style.transform = ''; el.animate([on, away], { duration: 200, easing: EASE, fill: 'forwards' }).onfinish = () => el.remove(); } };
  push(l); $('[data-back]', el).onclick = () => dismiss(l);
  return l;
}
function search() {
  const l = full(`<div class="fh"><button class="ic" data-back aria-label="Back">${ic('back')}</button><input placeholder="Search Talaria" enterkeyhint="search" autocomplete="off"><button class="ic" data-clear hidden aria-label="Clear">${ic('close')}</button></div><div class="fb"></div>`);
  const input = $('input', l.el), out = $('.fb', l.el), clear = $('[data-clear]', l.el);
  const show = () => {
    const q = input.value.trim().toLowerCase(); clear.hidden = !q;
    const hit = (s) => s.toLowerCase().includes(q);
    const doing = [['Write a mail', 'mail'], ['Find a role', 'apply'], ['Add a payment', 'money']].filter(([n]) => hit(n));
    const found = q ? [...D.mail.filter((m) => hit(m.from + m.subject)), ...D.applications.filter((a) => hit(a.role + a.company)), ...D.transactions.filter((t) => hit(t.payee))].slice(0, 14) : waiting().map((w) => find(w.ref));
    out.innerHTML = (found.length ? `<section><h2>${q ? 'Results' : 'Waiting for you'}</h2>${list(found.map((x) => row(x.id, { plain: 1 })))}</section>` : '')
      + (doing.length ? `<section><h2>Do something</h2>${list(doing.map(([n, m]) => `<button class="row p" data-form="${m}"><span class="lead">${tile(m)}</span><span class="tx"><b>${n}</b></span></button>`))}</section>` : '')
      || '<p style="padding:24px 16px;color:var(--text2)">Nothing matches. Try fewer letters.</p>';
  };
  input.oninput = show; clear.onclick = () => { input.value = ''; show(); input.focus(); };
  out.addEventListener('touchmove', () => input.blur(), { passive: true });
  show(); input.focus({ preventScroll: true });
}
function settings() {
  full(`<div class="fh"><button class="ic" data-back aria-label="Back">${ic('back')}</button><b>Settings</b></div><div class="fb">${['Appearance', 'Engine', 'Privacy', 'About'].map((n) => `<button class="row p"><span class="tx"><b>${n}</b></span>${ic('chevron')}</button>`).join('')}<section><h2>Modules</h2>${['mail', 'apply', 'money'].map((m) => `<button class="row p"><span class="lead">${tile(m)}</span><span class="tx"><b>${MOD[m][0]}</b></span>${ic('chevron')}</button>`).join('')}</section></div>`, 'slide');
}

/* ---------- snackbar ---------- */
let timer;
function toast(text, undo) {
  clearTimeout(timer);
  const box = $('#snack'), hide = () => { box.innerHTML = ''; $('#fab').classList.remove('up'); };
  // Above an open sheet's buttons, else above the tabs.
  setTimeout(() => {
    const foot = layers.at(-1)?.el.querySelector('.foot');
    box.style.bottom = foot ? `${innerHeight - foot.getBoundingClientRect().top + 10}px` : '';
  });
  box.innerHTML = `<div class="toast"><span>${text}</span>${undo ? '<button>Undo</button>' : ''}</div>`;
  $('#fab').classList.add('up');
  if (undo) $('button', box).onclick = () => { undo(); hide(); };
  const t = $('.toast', box); let x0;
  t.ontouchstart = (e) => { x0 = e.touches[0].clientX; }; t.ontouchmove = (e) => { t.style.transform = `translateX(${e.touches[0].clientX - x0}px)`; };
  t.ontouchend = (e) => { if (Math.abs(e.changedTouches[0].clientX - x0) > 80) hide(); else t.style.transform = ''; };
  timer = setTimeout(hide, undo ? 8000 : 4000);
}

document.addEventListener('click', (e) => {
  const b = e.target.closest('[data-open],[data-go],[data-filter],[data-form]'); if (!b) return;
  const d = b.dataset;
  if (d.form) return form(d.form);
  if (d.open) return openItem(d.open, d.list);
  if (d.go) return go(d.go);
  filter = d.filter; const x = $('.chips', scroller).scrollLeft, y = scroller.scrollTop; draw(); $('.chips', scroller).scrollLeft = x; scroller.scrollTop = y;
});
$('#search').onclick = search;
$('#fab').onclick = () => NEW[place] ? form(place) : menu('New', Object.entries(NEW).map(([m, [, n]]) => [n, m, () => form(m)]));
$('#proto').onclick = () => { cards = !cards; const u = new URL(location); u.searchParams.set('lists', cards ? 'cards' : 'flat'); history.replaceState({}, '', u); draw(); };
draw();
