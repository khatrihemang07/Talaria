/* Still pictures, made from the app's captured screens. Only what changes is redrawn. Invented data. */
const $ = (q, r = document) => r.querySelector(q);
const $$ = (q, r = document) => [...r.querySelectorAll(q)];
const el = (h) => {
  const t = document.createElement('template');
  t.innerHTML = h.trim();
  return t.content.firstElementChild;
};
const ic = (n) => `<svg viewBox="0 0 24 24" aria-hidden="true">${ICONS[n] ?? ICONS.dots}</svg>`;
const inr = (n) => '₹' + Math.round(n).toLocaleString('en-IN');

/* name, colour, icon, [subcategory, [[payee, amount, payments]]], amount of one with no subcategories */
const CATS = [
  ['Food', 'green', 'utensils', [
    ['Groceries', [['Kirana Corner', 28400, 31], ['Orchard Lane Fruits', 14900, 18], ['Greenleaf Mart', 9300, 7]]],
    ['Eating out', [['Spice Route Kitchen', 18600, 14], ['Dosa Point', 9700, 26], ['Chai Adda', 5880, 61]]],
    ['Delivery', [['Tiffin Box', 12400, 22], ['Quickbasket', 6520, 11]]],
  ]],
  ['Home', 'blue', 'house', [
    ['Rent', [['Shobha R', 117000, 6]]],
    ['Domestic help', [['Lalita (maid)', 27000, 6]]],
    ['Electricity', [['Voltgrid Electricity', 13400, 6]]],
    ['Gas', [['Blueflame Gas', 5700, 5]]],
    ['Water', [['City Water Board', 2400, 6]]],
  ]],
  ['Bills', 'lime', 'phone', [
    ['Mobile', [['Talkwave Mobile', 3594, 6]]],
    ['Internet', [['Fibrelink Internet', 7074, 6]]],
    ['Subscriptions', [['Streambox', 3894, 6], ['Cloud storage', 786, 6]]],
  ]],
  ['Transport', 'teal', 'train', [
    ['Fuel', [['Roadside Fuels', 14200, 9]]],
    ['Cabs', [['Zip Cabs', 9860, 38]]],
    ['Tolls', [['Expressway Tag', 1900, 12]]],
  ]],
  ['Travel', 'brown', 'plane', [
    ['Trains', [['Rail Desk', 6420, 5]]],
    ['Bus', [['Coastline Buses', 1880, 3]]],
    ['Flights', [['Skylark Air', 21300, 3]]],
    ['Hotels', [['Palm Court Stays', 14750, 2]]],
  ]],
  ['Shopping', 'pink', 'bag', [], 86400, [['Gadget Yard', 52140, 14], ['Loom and Thread', 34260, 9]]],
  ['Health', 'cyan', 'pill', [
    ['Pharmacy', [['Wellspring Pharmacy', 9870, 13]]],
    ['Doctor', [['Dr Iyer Clinic', 6500, 5]]],
  ]],
  ['Leisure', 'gold', 'ticket', [
    ['Sports', [['Baseline Courts', 3600, 12]]],
    ['Gym', [['Ironwood Gym', 9000, 6]]],
    ['Movies', [['Starlight Cinemas', 2940, 5]]],
    ['Events', [['Ticket Lane', 4200, 2]]],
  ]],
  ['Insurance', 'slate', 'shield', [], 18600, [['Harbour Life Cover', 18600, 2]]],
  ['Loans', 'red', 'bank', [], 322700, [['Northway Loan', 254100, 6], ['Harbour Card EMI', 68600, 7]]],
  ['Investments', 'indigo', 'rising', [
    ['Mutual funds', [['Summit Index Fund', 150000, 6]]],
    ['Stocks', [['Beacon Securities', 72000, 4]]],
  ]],
  ['Family', 'orange', 'heart', [
    ['Meera', [['Meera', 48000, 6]]],
    ['Kabir', [['Kabir', 30000, 5]]],
  ]],
  ['People', 'violet', 'people', [
    ['Friends', [['Priya Nambissan', 19800, 11], ['Karthik Or', 14200, 9]]],
  ]],
  ['Other', 'grey', 'dots', [
    ['Cash', [['Cash withdrawal', 12000, 4]]],
    ['Charges', [['Bank charges', 1180, 5]]],
    ['Taxes', [['Income tax', 8500, 1]]],
  ]],
];
const sum = (l) => l.reduce((a, x) => a + x, 0);
const subTotal = (s) => sum(s[1].map((p) => p[1]));
const total = (c) => (c[3].length ? sum(c[3].map(subTotal)) : c[4]);
const cat = (name) => CATS.find((c) => c[0] === name);
const catOfSub = (sub) => CATS.find((c) => c[3].some((s) => s[0] === sub));
const UNSORTED = 195584;
const SPENT = sum(CATS.map(total)) + UNSORTED;
const col = (c) => `var(--cat-${c})`;
const tile = (c, small) => `<span class="tx-tile${small ? ' small' : ''}" style="--c:${col(c[1])}">${ic(c[2])}</span>`;
const face = (name, h = 215) => {
  const w = name.split(' ');
  const i = (w[0][0] + (w.length > 1 ? w.at(-1)[0] : '')).toUpperCase();
  return `<span class="tx-face person s" style="--h:${h}">${i}</span>`;
};

/* ---------- Analysis ---------- */
function chart(app) {
  const months = [222000, 214000, 218000, 231000, 226000, 233000, SPENT - 1344000];
  const max = Math.max(...months);
  $$('.cols .col', app).forEach((b, m) => {
    const height = (months[m] / max) * 94;
    const stack = $('.stack', b);
    stack.style.height = height + '%';
    stack.innerHTML = [...CATS.map((c, k) => [col(c[1]), total(c) * (1 + (((k + m) % 5) - 2) * 0.06)]), ['var(--cat-unsorted)', UNSORTED]]
      .map(([c, v]) => `<i style="flex-grow:${v};background:${c}"></i>`)
      .join('');
    const value = $('.value', b);
    value.style.bottom = height + '%';
    value.textContent = months[m] >= 1e5 ? '₹' + (months[m] / 1e5).toFixed(2) + 'L' : '₹' + Math.round(months[m] / 1000) + 'k';
  });
  $('.tx-keys', app).innerHTML = [...CATS.map((c) => [c[0], col(c[1])]), ['Not sorted', 'var(--cat-unsorted)']]
    .map(([n, c]) => `<button type="button" class="tx-key" style="--c:${c}"><i></i><span>${n}</span></button>`)
    .join('');
  const figs = $$('.tx-figures dl > div dd b', app);
  figs[0].innerHTML = `<span>${inr(SPENT)}</span>`;
  figs[2].innerHTML = `<span>${inr(1504394 - SPENT)}</span>`;
}
const barOf = (v, max, c) => `<i class="cbar"><i style="width:${Math.max(2, (v / max) * 100)}%;background:${col(c)}"></i></i>`;
function opened(c, k) {
  const subs = c[3].map((s) => {
    const rows = s[1]
      .slice(0, 3)
      .map(([n, v, t]) => `<button class="pline">${face(n, (n.length * 47) % 360)}<span class="who"><b>${n}</b><small>${t} payments</small></span><span class="amt">${inr(v)}</span></button>`)
      .join('');
    return `<section class="sub-cat"><button class="shd"><b>${s[0]}</b>${barOf(subTotal(s), total(c), c[1])}<span class="amt">${inr(subTotal(s))}</span>${ic('chevron')}</button>${rows}</section>`;
  });
  return `<div class="opened" style="--c:${col(c[1])}">${subs.join('')}</div>`;
}
function categories(app, open, k) {
  const sec = $('.tx-cats-over', app);
  $('header', sec).innerHTML = `<h2>Categories</h2><span class="sub">${open ? 'Press ' + open + ' again to close it' : 'Press one to see what is in it'}</span>`;
  const rows = [...CATS].sort((a, b) => total(b) - total(a));
  const max = Math.max(...rows.map(total));
  const go = k + '-' + (open ? 'cats' : 'open');
  $('.rows', sec).innerHTML =
    rows
      .map((c) => {
        const on = c[0] === open;
        const line = `<button class="crow${on ? ' on' : ''}" ${c[0] === 'Food' ? `data-go="${go}"` : ''}>${tile(c)}<b class="cn">${c[0]}</b>${barOf(total(c), max, c[1])}<span class="amt">${inr(total(c))}</span>${ic(on ? 'down' : 'chevron')}</button>`;
        return on ? line + opened(c, k) : line;
      })
      .join('') +
    `<button class="crow"><span class="tx-tile" style="--c:var(--cat-unsorted)">${ic('question')}</span><b class="cn">Not sorted</b>${barOf(UNSORTED, max, 'unsorted')}<span class="amt">${inr(UNSORTED)}</span>${ic('chevron')}</button>`;
}
function analysis(k, view) {
  const app = load(k + '-ana6');
  $('.tx-stops', app)?.remove();
  chart(app);
  categories(app, view === 'open' ? 'Food' : null, k);
  /* The payees the app's own list names, made to agree with the categories above. */
  const most = CATS.flatMap((c) => (c[3].length ? c[3].flatMap((s) => s[1]) : c[5]).map((p) => [...p, c])).sort((a, b) => b[1] - a[1]);
  $$('.tx-paid .tx-prow', app).forEach((row, i) => {
    const [name, amount, payments, c] = most[i];
    row.innerHTML = `<span class="tx-face s" style="--c:${col(c[1])}">${ic(c[2])}</span> <span class="who"><b>${name}</b><small>${payments} payments</small></span> <span class="tx-amt">${inr(amount)}</span>`;
  });  const strip = $('.tx-strip', app);
  strip.outerHTML = `<button class="tx-strip surface sortline" data-go="${k}-sort"><span class="grow"><b>Sort 23 payees</b><small>${inr(UNSORTED)} not sorted</small></span>${ic('chevron')}</button>`;
  app._after = () => {
    const s = $('#scroll');
    const to = (q, up) => (s.scrollTop += $(q).getBoundingClientRect().top - s.getBoundingClientRect().top - up);
    if (view === 'cats' || view === 'open') to('.tx-cats-over', k === 'm' ? 64 : 20);
    if (view === 'end') s.scrollTop = s.scrollHeight;
    if (view === 'chart' && k === 'm') to('.tx-trend', 70);
  };
  return app;
}

/* ---------- Picker ---------- */
const chip = (label, colour, go, on) => `<button class="cchip${on ? ' on' : ''}" style="--c:${col(colour)}" ${go ? `data-go="${go}"` : ''}><i></i>${label}${on ? ic('check') : ''}</button>`;
const USED = [['Groceries', 'green'], ['Eating out', 'green'], ['Cabs', 'teal'], ['Shopping', 'pink'], ['Friends', 'violet']];
function pickBody(k, view, payee) {
  const search = `<label class="mfind">${ic('search')}<input class="field" placeholder="Search categories" value="${view === 'find' ? 'ca' : ''}"></label>`;
  let list;
  if (view === 'find') {
    const hit = [['Cabs', 'Transport'], ['Cash', 'Other']];
    list = `<div class="hits">${hit.map(([s, p]) => `<button class="hit">${tile(cat(p), true)}<span><b>${s}</b><small>in ${p}</small></span></button>`).join('')}<button class="hit">${ic('plus')}<span><b>New category “ca”</b><small>At the top, or inside another</small></span></button></div>`;
  } else {
    list = `<h3>Most used</h3><div class="used">${USED.map(([n, c]) => chip(n, c, null, n === (payee ? '' : 'Groceries'))).join('')}</div><h3>All categories</h3><div class="tree">${CATS.map(
      (c) => `<div class="branch"><button class="top">${tile(c, true)}<b>${c[0]}</b></button><div class="kids">${c[3].map((s) => chip(s[0], c[1], null, !payee && s[0] === 'Groceries')).join('')}</div></div>`,
    ).join('')}</div><button type="button" class="nav">${ic('plus')}<span class="lbl">New category</span></button>`;
  }
  return `<h2>Category for ${payee ?? 'Kirana Corner'}</h2><div data-go="${k}-${view === 'find' ? 'pick' : 'find'}">${search}</div><div class="plist">${list}</div>`;
}
function picker(k, view) {
  const app = load(k + '-pick');
  $('.nowbar', app)?.remove();
  $$('[style*="--cat-gold"]', app).forEach((e) => e.style.setProperty('--c', col('green')));
  const box = $('.tx-picker', app);
  box.classList.add('two');
  box.innerHTML = pickBody(k, view);
  const dlg = box.closest('[role=dialog]');
  if (k === 'd') Object.assign(dlg.style, { left: '780px', top: '64px', width: '484px', maxHeight: 'calc(100% - 80px)' });
  return app;
}

/* ---------- Sorting ---------- */
const NAMES = [
  ['Rohan Bhandiwad', 'person', 41450, 9, '6 Nov', [['Friends', 'violet'], ['Rent', 'blue'], ['Domestic help', 'blue']]],
  ['Gadget Galaxy', 'shop', 28900, 4, '2 Dec', [['Shopping', 'pink'], ['Subscriptions', 'lime'], ['Events', 'gold']]],
  ['Priya Nambissan', 'person', 24200, 7, '24 Dec', [['Friends', 'violet'], ['Meera', 'orange'], ['Rent', 'blue']]],
  ['Sri Lakshmi Stores', 'shop', 18640, 23, '22 Dec', [['Groceries', 'green'], ['Eating out', 'green'], ['Shopping', 'pink']]],
  ['Karthik Or', 'person', 16500, 5, '10 Dec', [['Friends', 'violet'], ['Domestic help', 'blue'], ['Fuel', 'teal']]],
  ['Green Auto Works', 'shop', 12300, 3, '18 Nov', [['Fuel', 'teal'], ['Charges', 'grey'], ['Shopping', 'pink']]],
  ['Nandini Cafe', 'shop', 6240, 19, '21 Dec', [['Eating out', 'green'], ['Delivery', 'green'], ['Groceries', 'green']]],
];
function sorting(k, view) {
  const app = load(k + '-who');
  $('.nowbar', app)?.remove();
  const dlg = $('[aria-label="Who is this?"]', app);
  dlg.setAttribute('aria-label', 'Sort payees');
  dlg.classList.add('sorter');
  const placed = view === 'placed';
  const filter = view === 'people' ? 'People' : 'All';
  const rows = NAMES.filter((n) => filter === 'All' || n[1] === 'person')
    .map(([name, kind, amt, times, last, sugg], i) => {
      const who = kind === 'person' ? face(name, [215, 330, 150, 38][i % 4]) : `<span class="tx-face s" style="--c:var(--cat-unsorted)">${ic('bag')}</span>`;
      const done = placed && i === 0;
      const under = done
        ? `<div class="done">${ic('check')}<span>Placed in People, Friends. All 9 payments.</span><button class="link" data-go="${k}-sort">Undo</button></div>`
        : `<div class="sugg">${sugg.map(([n, c], j) => chip(n, c, i === 0 && j === 0 ? k + '-placed' : null)).join('')}<button class="cchip other" data-go="${k}-other">Other…</button></div>`;
      return `<div class="srow${done ? ' gone' : ''}"><div class="sh1">${who}<span class="who"><b>${name}</b><small>${times} payments, last ${last}</small></span><span class="amt">${inr(amt)}</span></div>${under}</div>`;
    })
    .join('');
  const segs = ['All', 'Shops', 'People']
    .map((s) => `<button type="button" role="radio" aria-checked="${s === filter}" ${s === 'People' ? `data-go="${k}-people"` : s === 'All' ? `data-go="${k}-sort"` : ''}>${s}</button>`)
    .join('');
  const head = $('header.mh', dlg);
  head.innerHTML = `<b>Sort payees</b> <span class="pos">${placed ? '22 left' : '23 left'}</span> <button type="button" class="ibtn" aria-label="Close" data-go="${k}-end">${ic('close')}</button>`;
  $('.tx-who', dlg).outerHTML = `<div class="stools"><div class="seg" role="radiogroup">${segs}</div><label class="mfind">${ic('search')}<input class="field" placeholder="Search payees"></label></div><div class="slist">${rows}</div><footer class="mf"><button type="button" class="btn" data-go="${k}-end">Done</button><span class="sub">Largest first. Stop any time: what you placed stays.</span></footer>`;
  if (view === 'other') {
    const pop = el(`<div role="dialog" class="dialog menu pop over"><div class="grab"></div><div class="tx-picker two">${pickBody(k, 'pick', 'Rohan Bhandiwad')}</div></div>`);
    dlg.after(el('<div class="scrim"></div>'), pop);
  }
  return app;
}

/* ---------- Settings ---------- */
const COLOURS = ['blue', 'orange', 'violet', 'green', 'pink', 'gold', 'teal', 'red', 'indigo', 'grey', 'cyan', 'brown', 'lime', 'slate'];
const ICON_SET = ['house', 'heart', 'people', 'basket', 'bag', 'utensils', 'train', 'plane', 'bank', 'rising', 'dots', 'pill', 'book', 'ticket', 'gift', 'phone', 'paw', 'tools', 'shield'];
function settings(k, view) {
  const app = load(k + '-cats');
  $('.nowbar', app)?.remove();
  const list = $('.tx-cats', app);
  const openOf = view === 'edit' ? 'Health' : view === 'list' ? null : 'Food';
  const rows = CATS.map((c) => {
    const open = c[0] === openOf;
    const n = c[3].length;
    const row = `<div class="catrow two">
      <button class="fold" aria-label="Subcategories of ${c[0]}" ${c[0] === 'Food' ? `data-go="${k}-${open ? 'list' : 'set'}"` : ''}>${ic(open ? 'down' : 'chevron')}</button>
      <button class="tilebtn" ${c[0] === 'Health' ? `data-go="${k}-edit"` : ''}>${tile(c)}</button>
      <span class="nm"><b>${c[0]}</b><small>${n ? n + (n > 1 ? ' subcategories' : ' subcategory') : 'No subcategories'}</small></span>
      <button type="button" class="switch" role="switch" aria-checked="true" aria-label="Count ${c[0]} as spent"></button></div>`;
    if (!open) return `<div class="catbox">${row}</div>`;
    if (view === 'edit') {
      return `<div class="catbox">${row}<div class="editing">
        <input class="field" value="${c[0]}" aria-label="Name">
        <div class="swatches" role="group" aria-label="Colour">${COLOURS.map((x) => `<button class="sw" style="--c:${col(x)}" aria-label="${x}" aria-pressed="${x === c[1]}">${x === c[1] ? ic('check') : ''}</button>`).join('')}</div>
        <div class="iconpick">${ICON_SET.map((x) => `<button class="ibtn" aria-label="${x}" aria-pressed="${x === c[2]}">${ic(x)}</button>`).join('')}</div>
        <div class="move"><button class="btn">Move into another category</button><button class="btn danger" data-go="${k}-remove">${ic('trash')}Remove category</button></div></div></div>`;
    }
    const kids = c[3]
      .map((s, i) => `<div class="kid"><input class="field bare" value="${s[0]}" aria-label="Name"><small>${s[1].length} payees</small><button class="ibtn" aria-label="Move or remove ${s[0]}" ${i === 2 ? `data-go="${k}-move"` : ''}>${ic('more')}</button></div>`)
      .join('');
    return `<div class="catbox">${row}<div class="kids2">${kids}<form class="addkid"><input class="field" placeholder="New in ${c[0]}"><button type="button" class="btn">Add</button></form></div></div>`;
  }).join('');
  list.innerHTML = `<div class="cathead"><span>Category</span><span>Count as spent</span></div>${rows}`;
  const add = $('.tx-addrow input', app);
  if (add) add.placeholder = 'New category';
  const dlgs = $$('[role=dialog]', app);
  const host = dlgs.at(-1);
  if (view === 'move') {
    const m = el(`<div role="dialog" class="dialog menu pop over"><div class="grab"></div><div class="tx-picker two"><h2>Delivery</h2><p class="sub">Move it, with its 2 payees</p><div class="plist"><button class="hit">${ic('up')}<span><b>Make it a category of its own</b></span></button>${CATS.filter((c) => c[0] !== 'Food').map((c) => `<button class="hit">${tile(c, true)}<span><b>Into ${c[0]}</b></span></button>`).join('')}</div><button class="nav danger">${ic('trash')}<span class="lbl">Remove Delivery</span></button></div></div>`);
    host.after(el('<div class="scrim"></div>'), m);
  }
  if (view === 'remove') {
    const m = el(`<div role="dialog" class="dialog menu pop over small"><div class="grab"></div><div class="tx-picker two"><h2>Remove Health?</h2><p>Its 2 subcategories go with it. Their 2 payees and 18 payments need a new place.</p><button class="act2"><span>Move them to</span><b>Other ${ic('down')}</b></button><button class="btn danger">Remove Health</button><button class="btn" data-go="${k}-edit">Cancel</button></div></div>`);
    host.after(el('<div class="scrim"></div>'), m);
  }
  app._after = () => {
    const body = list.closest('.sbody');
    const target = view === 'edit' || view === 'remove' ? $$('.catbox', list)[6] : null;
    if (target && body) body.scrollTop += target.getBoundingClientRect().top - body.getBoundingClientRect().top - (k === 'm' ? 8 : 40);
  };
  return app;
}

/* ---------- the pictures ---------- */
function load(key) {
  const real = REAL[key];
  for (const [n, v] of real.html) if (n !== 'data-theme') document.documentElement.setAttribute(n, v);
  document.body.className = real.cls.replace('is-anim', '') + (EMBED ? ' bare' : '');
  const app = el(`<div class="shot">${real.body}</div>`);
  $$('.modulebars, .toasts', app).forEach((e) => e.remove());
  return app;
}
const FLOWS = [
  ['cats-chart', (k) => analysis(k, 'chart'), 'Analysis: the chart has one colour for each top category. Fourteen of them.'],
  ['cats', (k) => analysis(k, 'cats'), 'Top categories only. Press Food.'],
  ['open', (k) => analysis(k, 'open'), 'Food opens in place: its subcategories and their payees. Press Food again to close.'],
  ['end', (k) => analysis(k, 'end'), 'One line at the end of Analysis opens sorting. Press it.'],
  ['pick', (k) => picker(k, 'pick'), 'Category picker. Press a top category and stop there, or a subcategory. Press the search box.'],
  ['find', (k) => picker(k, 'find'), 'Searching finds both levels.'],
  ['sort', (k) => sorting(k, 'sort'), 'Every unplaced payee, largest first. Press “Friends” on the first one, or People.'],
  ['placed', (k) => sorting(k, 'placed'), 'Placed with one press, with Undo. The row leaves when the window is next drawn.'],
  ['people', (k) => sorting(k, 'people'), 'Only people.'],
  ['other', (k) => sorting(k, 'other'), '“Other…” opens the same picker.'],
  ['list', (k) => settings(k, 'list'), 'Settings, Categories. The arrow opens a category. Press it on Food. Press the Health tile to edit.'],
  ['set', (k) => settings(k, 'set'), 'Rename in place, add at the bottom. Press the dots beside Delivery.'],
  ['move', (k) => settings(k, 'move'), 'Move into another category, make it a category of its own, or remove it.'],
  ['edit', (k) => settings(k, 'edit'), 'A top category: name, colour, icon, move, remove.'],
  ['remove', (k) => settings(k, 'remove'), 'Removing asks where the payments go.'],
];
const ALIAS = { 'd-sortline': 'd-end' };
const query = new URLSearchParams(location.search);
const EMBED = query.has('bare');
let theme = query.get('theme') ?? 'light';
function show() {
  const hash = location.hash.slice(1) || 'd-cats-chart';
  const id = ALIAS[hash] ?? hash;
  const k = id[0];
  const name = id.slice(2);
  const at = Math.max(0, FLOWS.findIndex((f) => f[0] === name));
  const cap = $('#cap');
  document.documentElement.dataset.theme = theme;
  /* A phone picture needs a phone's width for the app's own styles: on a wide window it is framed. */
  if (k === 'm' && innerWidth > 700) {
    document.body.className = 'framed';
    $('#root').innerHTML = `<iframe src="view.html?bare&theme=${theme}#${id}" title="Phone"></iframe>`;
  } else {
    const root = $('#root');
    root.innerHTML = '';
    const app = FLOWS[at][1](k);
    root.append(app);
    app._after?.();
  }
  document.documentElement.dataset.theme = theme;
  if (EMBED) document.body.classList.add('bare');
  const step = (d) => (location.hash = k + '-' + FLOWS[(at + d + FLOWS.length) % FLOWS.length][0]);
  cap.innerHTML = `<a href="index.html">All pictures</a><p>${FLOWS[at][2]}</p><button id="sz">${k === 'd' ? 'Phone' : 'Desktop'}</button><button id="th">Light or dark</button><button id="pv">← Before</button><button id="nx">Next →</button>`;
  $('#pv').onclick = () => step(-1);
  $('#nx').onclick = () => step(1);
  $('#sz').onclick = () => (location.hash = (k === 'd' ? 'm-' : 'd-') + name);
  $('#th').onclick = () => {
    theme = theme === 'dark' ? 'light' : 'dark';
    show();
  };
}
$('#root').addEventListener('click', (e) => {
  e.preventDefault();
  const go = e.target.closest('[data-go]');
  if (go) location.hash = go.dataset.go;
});
addEventListener('hashchange', show);
document.fonts.ready.then(show);
