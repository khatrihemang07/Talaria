'use strict';
/* Shell: helpers, state, review bar, navigation, layers, toasts, keyboard. */
var $ = function(id){ return document.getElementById(id); };
function h(sel, attrs){
  var parts = sel.split('.'), el = document.createElement(parts[0] || 'div');
  if(parts.length > 1) el.className = parts.slice(1).join(' ');
  if(el.tagName === 'BUTTON') el.type = 'button';
  for(var k in (attrs || {})){
    var v = attrs[k];
    if(v == null || v === false) continue;
    if(k.slice(0,2) === 'on') el.addEventListener(k.slice(2), v);
    else if(k === 'text') el.textContent = v;
    else if(k === 'html') el.innerHTML = v;
    else if(k === 'value') el.value = v;
    else if(k === 'checked') el.checked = v;
    else el.setAttribute(k, v === true ? '' : v);
  }
  for(var i = 2; i < arguments.length; i++) add(el, arguments[i]);
  return el;
}
function add(el, c){
  if(c == null || c === false) return el;
  if(Array.isArray(c)) c.forEach(function(x){ add(el, x); });
  else el.appendChild(typeof c === 'object' ? c : document.createTextNode(String(c)));
  return el;
}
function clear(el){ while(el.firstChild) el.removeChild(el.firstChild); return el; }
function by(sel, root){ return Array.prototype.slice.call((root || document).querySelectorAll(sel)); }
var P = {
  home:'<path d="M4 11 12 4l8 7M6 9.5V20h12V9.5"/>',
  mail:'<rect x="3" y="5.5" width="18" height="13" rx="2.5"/><path d="m4 8 8 6 8-6"/>',
  apply:'<path d="M20 4 3.5 11l6.5 2.5L12.5 20 20 4Z"/><path d="m10 13.5 4-4"/>',
  money:'<path d="M7 5h11M7 9.500h11M7 5c8 0 8 9 0 9h-.500L15 20"/>',
  resume:'<path d="M7 3.500h7l4 4V20.500H7Z"/><path d="M10 11h5M10 15h5"/>',
  settings:'<circle cx="12" cy="12" r="3"/><path d="M12 3v3M12 18v3M3 12h3M18 12h3M5.600 5.600l2.100 2.100M16.300 16.300l2.100 2.100M5.600 18.400l2.100-2.100M16.300 7.700l2.100-2.100"/>',
  today:'<circle cx="12" cy="12" r="4"/><path d="M12 3v2M12 19v2M3 12h2M19 12h2M5.6 5.6 7 7M17 17l1.4 1.4M5.6 18.4 7 17M17 7l1.4-1.4"/>',
  moon:'<path d="M19 14.5A7.5 7.5 0 0 1 9.5 5a7.5 7.5 0 1 0 9.5 9.5Z"/>',
  chevron:'<path d="m9.5 5 7 7-7 7"/>', back:'<path d="m14.5 5-7 7 7 7"/>', close:'<path d="M6 6l12 12M18 6 6 18"/>',
  up:'<path d="m6 14 6-6 6 6"/>', down:'<path d="m6 10 6 6 6-6"/>',
  more:'<path d="M5 12h.1M12 12h.1M19 12h.1" stroke-width="3"/>',
  side:'<rect x="3.5" y="5" width="17" height="14" rx="2.5"/><path d="M9.5 5v14"/>',
  plus:'<path d="M12 5v14M5 12h14"/>', check:'<path d="m5 12.5 4.5 4.5L19 7.5"/>',
  search:'<circle cx="11" cy="11" r="6"/><path d="m20 20-4.5-4.5"/>',
  note:'<path d="M5 4.500h14v11l-4 4H5Z"/><path d="M19 15.500h-4v4M8.500 9h7M8.500 12.500h4"/>',
  person:'<circle cx="12" cy="8.500" r="3.500"/><path d="M5 20c1-4 4-5.500 7-5.500s6 1.500 7 5.500"/>',
  house:'<path d="M4 11 12 4l8 7M6 9.5V20h12V9.5"/><path d="M10 20v-5h4v5"/>',
  heart:'<path d="M12 20s-7.5-4.4-7.5-10A4.2 4.2 0 0 1 12 7.4 4.2 4.2 0 0 1 19.5 10c0 5.600-7.500 10-7.500 10Z"/>',
  people:'<circle cx="9" cy="9" r="3.2"/><path d="M3.5 19c.6-3.3 2.8-5 5.5-5s4.900 1.700 5.500 5"/><path d="M15.500 6a3 3 0 0 1 0 5.800M17 14.300c2 .600 3.200 2.200 3.600 4.700"/>',
  basket:'<path d="M4 10h16l-1.700 9H5.700ZM8 10l3-6M16 10l-3-6M9.500 13.500v2.500M14.500 13.500v2.500"/>',
  bag:'<path d="M5.500 8h13l-1 12h-11ZM9 10V7a3 3 0 0 1 6 0v3"/>',
  food:'<path d="M7 4v16M4.500 4v5a2.500 2.500 0 0 0 5 0V4M17 4c-2 1.500-3 4-3 8h3Zm0 8v8"/>',
  car:'<path d="M5 16v-4l2-5h10l2 5v4ZM5 12h14M7.500 16v2.500M16.500 16v2.500M8 14h.1M16 14h.1"/>',
  bank:'<path d="M4 9 12 4l8 5ZM6 10v7M10 10v7M14 10v7M18 10v7M4 20h16"/>',
  rising:'<path d="m4 17 5.500-6 3.500 3.500L20 7M15 7h5v5"/>',
  dots:'<circle cx="6" cy="12" r="1.200"/><circle cx="12" cy="12" r="1.200"/><circle cx="18" cy="12" r="1.200"/>',
  question:'<path d="M8.500 9a3.500 3.500 0 1 1 5 3.200c-1 .600-1.500 1.200-1.500 2.600M12 18.500v.1"/>',
  gift:'<path d="M4 9h16v4H4ZM6 13v7h12v-7M12 9v11M12 9c-5 0-4.500-5-2-4.500S12 9 12 9Zm0 0c5 0 4.500-5 2-4.500S12 9 12 9Z"/>',
  book:'<path d="M12 7c-2-2-5-2-8-1.500v13c3-.500 6-.500 8 1.500 2-2 5-2 8-1.500v-13C17 5 14 5 12 7Zm0 0v13"/>',
  plane:'<path d="m3 13 18-8-5 15-4-6-9-1Zm9 1 4-4"/>',
  star:'<path d="m12 4 2.400 5 5.600.700-4.100 3.800 1.100 5.500-5-2.800-5 2.800 1.100-5.500L4 9.700 9.600 9Z"/>',
  bolt:'<path d="M13 3 5 13.500h6L10 21l8-10.500h-6Z"/>',
  swap:'<path d="M4 8h14l-3.500-3.500M20 16H6l3.500 3.500"/>',
  inn:'<path d="M17 7 7 17M7 9v8h8"/>',
  card:'<rect x="3.5" y="5.500" width="17" height="13" rx="2.500"/><path d="M3.500 10h17M7 15h3"/>',
  calendar:'<rect x="4" y="5.500" width="16" height="14.500" rx="2.500"/><path d="M4 10h16M8.500 3.500v4M15.500 3.500v4"/>',
  pencil:'<path d="m5 19 1-4L16 5l3 3L9 18ZM14 7l3 3"/>',
  trash:'<path d="M5 7h14M10 7V4.500h4V7M7 7l1 13h8l1-13"/>',
  lock:'<rect x="5" y="10.500" width="14" height="9.500" rx="2"/><path d="M8 10.500V8a4 4 0 0 1 8 0v2.500"/>',
  warn:'<path d="M12 4 3 20h18ZM12 10v4.500M12 17.200v.1"/>',
  file:'<path d="M7 3.500h7l4 4V20.500H7Z"/><path d="M14 3.500v4h4"/>'
};
function icon(n){
  var s = document.createElement('span'); s.style.display = 'contents'; s.setAttribute('aria-hidden','true');
  s.innerHTML = '<svg viewBox="0 0 24 24">' + P[n] + '</svg>'; return s;
}
function slug(s){ return String(s).toLowerCase().replace(/[^a-z0-9]+/g, '-'); }
function tile(n){ return h('span.tile.' + n, {'aria-hidden':'true'}, icon(n)); }
function btn(text, run, cls, attrs){ return h('button.btn' + (cls || ''), Object.assign({text:text, 'data-f':'b-' + slug(text), onclick:run}, attrs || {})); }
function ibtn(label, ic, run, attrs){ return h('button.ibtn', Object.assign({'aria-label':label, title:label, onclick:run, 'data-f':'i-' + slug(label)}, attrs || {}), icon(ic)); }

/* ---------- state ---------- */
var S = {state:'normal', theme:'light', device:'mac', month:'2026-11', tab:'overview', mini:false, q:'',
  fcat:'', facct:'', fdir:'', fpayee:'', from:'', to:'', tmonth:'2026-11', sel:null, psel:null, checked:{}, limit:150, place:'money', renaming:false, allEarlier:false,
  bday:null, an:{kind:'6', span:null}, anAcct:'', anView:'flow'};

function readHash(){
  var q = new URLSearchParams(location.hash.slice(1));
  function one(k, list, d){ return list.indexOf(q.get(k)) >= 0 ? q.get(k) : d; }
  S.state = one('state', ['normal','empty'], 'normal');
  S.theme = one('theme', ['light','dark'], window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light');
  S.device = one('width', ['desktop','phone'], 'desktop') === 'phone' ? 'phone' : 'mac';
  S.month = one('month', MONTHS, '2026-11');
  S.tab = one('tab', ['overview','tx','balances','analysis'], 'overview');
  S.tmonth = S.month;
}
function hashNow(){ return 'state=' + S.state + '&theme=' + S.theme + '&width=' + (S.device === 'phone' ? 'phone' : 'desktop'); }
function writeHash(){
  var t = '#' + hashNow() + (S.month !== '2026-11' ? '&month=' + S.month : '') + (S.tab !== 'overview' ? '&tab=' + S.tab : '');
  if(t !== location.hash){ try{ history.replaceState(null, '', t); }catch(e){} }
}

/* ---------- device ---------- */
var mode = 'desk';
function phone(){ return mode === 'phone'; }
function setDevice(){
  var real = window.innerWidth < 700, d = $('device'), stage = $('stage');
  document.body.classList.toggle('is-real', real);
  var framed = !real && S.device === 'phone';
  d.classList.toggle('framed', framed);
  d.style.height = framed ? Math.min(844, stage.clientHeight - 24) + 'px' : '';
  mode = real || framed ? 'phone' : d.clientWidth <= 1100 ? 'tablet' : 'desk';
  d.classList.toggle('is-phone', mode === 'phone');
  d.classList.toggle('is-tablet', mode === 'tablet');
  d.classList.toggle('is-touch', mode !== 'desk');
  d.classList.toggle('is-mini', S.mini && mode !== 'phone');
  d.style.setProperty('--sw', (S.mini ? 64 : mode === 'tablet' ? 200 : 232) + 'px');
}
function applyLook(){ document.documentElement.setAttribute('data-theme', S.theme); }

/* ---------- reviewer's bar ---------- */
function drawReview(){
  var bar = clear($('review'));
  function seg(label, options, value, set){
    return h('div.rg', {role:'group', 'aria-label':label}, h('span.rl', {text:label}), options.map(function(o){
      return h('button.rb', {'aria-pressed':String(o[0] === value), text:o[1], 'data-f':'r-' + slug(label) + '-' + o[0], onclick:function(){ set(o[0]); }});
    }));
  }
  function show(fn){ return function(){ closeAll(); if(S.state !== 'normal'){ S.state = 'normal'; reset(); } S.place = 'money'; fn(); $('scroll').scrollTop = 0; }; }
  var states = [['A day not covered', show(function(){ openBalances(TODAY); })],
    ['Before a first statement', show(function(){ openBalances('2025-10-31'); })],
    ['Nothing known', show(function(){ openBalances('2025-09-30'); })],
    ['Month partly in', show(function(){ S.an = {kind:'custom', span:{from:'2026-09-01', to:TODAY}}; goTab('analysis'); })],
    ['Out above in', show(function(){ S.an = {kind:'3', span:{from:'2026-07-01', to:'2026-09-30'}}; goTab('analysis'); })],
    ['Long history', show(function(){ S.an = {kind:'custom', span:{from:'2025-10-01', to:TODAY}}; S.anView = 'balance'; goTab('analysis'); })],
    ['No comparison', show(function(){ S.an = {kind:'12', span:null}; goTab('analysis'); })]];
  add(bar, [seg('State', [['normal','Normal'],['empty','Empty']], S.state, function(v){ S.state = v; reset(); }),
    h('div.rg', {role:'group', 'aria-label':'Show'}, h('span.rl', {text:'Show'}), states.map(function(x){ return h('button.rb', {text:x[0], 'data-f':'r-show-' + slug(x[0]), onclick:x[1]}); })),
    seg('Theme', [['light','Light'],['dark','Dark']], S.theme, function(v){ S.theme = v; applyLook(); render(); }),
    seg('Width', [['mac','Desktop'],['phone','Phone']], S.device, function(v){ closeAll(); S.device = v; setDevice(); render(); })]);
}

/* bottom centre of the content, above whatever is fixed there: the small bar, the tabs, a sheet's footer */
function placeToasts(){
  var box = $('toasts'), d = $('device').getBoundingClientRect(), top = d.bottom, sheet = stack[stack.length - 1];
  var over = phone() && sheet ? [sheet.node.querySelector('.mf')] : [document.querySelector('.selbar'), phone() && $('tabs')];
  over.forEach(function(e){ if(e && e.offsetParent !== null && e.offsetHeight && !e.classList.contains('away')) top = Math.min(top, e.getBoundingClientRect().top); });
  box.style.bottom = (d.bottom - top + 8) + 'px';
}
var toastTimer;
function toast(msg, undo){
  var box = $('toasts'), t;
  function gone(){ if(t.parentNode) t.parentNode.removeChild(t); }
  t = h('div.toast', null, h('span', {text:msg}), undo && h('button', {text:'Undo', onclick:function(){ gone(); undo(); }}),
    mode !== 'phone' && h('button.tx', {'aria-label':'Dismiss', onclick:gone}, icon('close')));
  clear(box).appendChild(t); placeToasts();
  clearTimeout(toastTimer);
  function arm(ms){ clearTimeout(toastTimer); toastTimer = setTimeout(gone, ms); }
  arm(undo ? 8000 : 4000);
  ['focusin','mouseenter','pointerdown'].forEach(function(e){ t.addEventListener(e, function(){ clearTimeout(toastTimer); }); });
  ['focusout','mouseleave'].forEach(function(e){ t.addEventListener(e, function(){ arm(4000); }); });
}

/* ---------- layers ---------- */
var stack = [], pressed = false, acted = 0;
/* a field saves as it is left, which a press does: redraw only once that press has landed */
function afterPress(run){
  if(pressed) document.addEventListener('pointerup', function(){ setTimeout(run, 0); }, {once:true, capture:true});
  else setTimeout(run, 0);
}
function syncInert(){
  $('app').inert = stack.length > 0;
  stack.forEach(function(l, i){ l.node.inert = l.scrim.inert = i < stack.length - 1; });
}
/* draw(l) fills l.node; l.home() names the row that focus returns to */
function openLayer(cls, name, draw){
  var a = document.activeElement;
  var l = {back:a && a.getAttribute('data-f'), draw:draw, cls:cls};
  acted = Date.now();
  l.scrim = h('div.scrim', {onclick:function(){ closeLayer(l); }});
  l.node = h('div.dialog.' + cls.split(' ').join('.'), {role:'dialog', 'aria-modal':'true', 'aria-label':name, tabindex:'-1'});
  add($('layers'), [l.scrim, l.node]);
  stack.push(l); syncInert();
  draw(l);
  if(!l.node.contains(document.activeElement)) l.node.focus({preventScroll:true});
  placeToasts();
  setTimeout(placeToasts, 320); /* again once a sheet has come up */
  return l;
}
function closeLayer(l){
  var i = stack.indexOf(l); if(i < 0) return;
  stack.splice(i, 1); l.node.remove(); l.scrim.remove(); syncInert();
  placeToasts();
  var key = l.home && l.home();
  if(!(key && focusKey(key))) focusKey(l.back, true);
}
function closeAll(){ while(stack.length) closeLayer(stack[stack.length - 1]); }
function focusKey(key, fallback){
  var root = stack.length ? stack[stack.length - 1].node : $('device');
  var el = key && (by('[data-f="' + key + '"]', root)[0] || (stack.length ? null : by('[data-f="' + key + '"]', $('review'))[0]));
  if(el && !el.disabled){ el.focus({preventScroll:true}); return true; }
  if(fallback){ var alt = stack.length ? root : (phone() ? $('tabs') : $('nav')).querySelector('[aria-current]'); if(alt) alt.focus({preventScroll:true}); }
  return false;
}
/* the dialog every item opens in */
function frame(l, o){
  var old = l.node.querySelector('.mbody'), top = old && l.shown === o.id ? old.scrollTop : 0;
  l.shown = o.id;
  var grab = h('div.grab', {'aria-hidden':'true'});
  var hd = h('header.mh', null, tile('money'), h('b', {text:o.name || 'Transactions'}), h('span.pos', {text:o.pos || '', 'aria-live':'polite'}),
    l.step && h('button.ibtn', {'aria-label':'Previous', title:'Previous (K)', 'data-f':'m-prev', disabled:!o.prev, onclick:function(){ l.step(-1); }}, icon('back')),
    l.step && h('button.ibtn', {'aria-label':'Next', title:'Next (J)', 'data-f':'m-next', disabled:!o.next, onclick:function(){ l.step(1); }}, icon('chevron')),
    ibtn('Close', 'close', function(){ closeLayer(l); }, {'data-f':'m-close'}));
  var had = l.node.contains(document.activeElement) && document.activeElement.getAttribute('data-f');
  var body = h('div.mbody', null, h('div.mc', null, o.body));
  add(clear(l.node), [grab, hd, body, h('footer.mf', null, o.foot)]);
  body.scrollTop = top;
  if(had) focusKey(had) || l.node.focus({preventScroll:true});
}
function confirmBox(title, text, yes, run){
  openLayer('confirm', title, function(l){
    add(clear(l.node), [h('h2', {text:title}), h('p', {text:text}), h('div.actions', null,
      btn('Cancel', function(){ closeLayer(l); }),
      btn(yes, function(){ closeLayer(l); run(); }, '.primary', {'data-main':true}))]);
    l.node.querySelector('button').focus();
  });
}
function menuBox(title, rows){
  openLayer('menu', title, function(l){
    add(clear(l.node), rows.map(function(r){ return h('button.nav', {onclick:function(){ closeLayer(l); r[2](); }}, icon(r[1]), h('span.lbl', {text:r[0]})); }));
    l.node.querySelector('button').focus();
  });
}
/* a change has happened: show it everywhere and offer the way back */
function done(undo, message){
  render(); refocus();
  toast(message, undo && function(){ undo(); render(); toast('Undone.'); refocus(); });
}
/* never leave the keyboard nowhere */
function refocus(){
  if(document.activeElement !== document.body) return;
  if(stack.length) stack[stack.length - 1].node.focus({preventScroll:true});
  else focusKey(S.tab === 'tx' ? 'row-' + S.sel : 'tab-' + S.tab) || focusKey('tab-' + S.tab);
}

/* ---------- landscape ---------- */
function rng(seed){ return function(){ return (seed = (seed * 16807) % 2147483647) / 2147483647; }; }
function paintBand(){
  var band = $('band'), W = $('main').clientWidth || 1200, H = band.offsetHeight || 60, svg = band.querySelector('.scene');
  function smooth(t){ t = Math.max(0, Math.min(1, t)); return t * t * (3 - 2 * t); }
  var low = H - 8, high = H * .34, from = phone() ? W * .35 : W * .6;
  function limit(x){ return low + (high - low) * smooth((x - from) / Math.max(200, W * .3)); }
  var fx = function(v){ return v.toFixed(1); };
  var out = '<defs><linearGradient id="sk" x1="0" y1="0" x2="0" y2="1"><stop offset="0" style="stop-color:var(--sky2);stop-opacity:0"/><stop offset=".45" style="stop-color:var(--sky2)"/><stop offset="1" style="stop-color:var(--sky3)"/></linearGradient><linearGradient id="side-fade" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#fff" stop-opacity=".12"/><stop offset=".3" stop-color="#fff" stop-opacity=".28"/><stop offset=".5" stop-color="#fff" stop-opacity=".68"/><stop offset=".72" stop-color="#fff" stop-opacity="1"/></linearGradient><mask id="melt" maskUnits="userSpaceOnUse" x="0" y="0" width="' + W + '" height="' + H + '"><rect width="' + W + '" height="' + H + '" fill="url(#side-fade)"/></mask></defs><g mask="url(#melt)"><rect width="' + W + '" height="' + H + '" fill="url(#sk)"/>';
  [[311,0,190],[97,.18,140],[523,.38,110],[877,.6,84]].forEach(function(L, i){
    var rd = rng(L[0]), step = Math.max(40, Math.min(L[2], W / (5 + i * 2))), pts = [];
    for(var x = -step; x <= W + step * 2; x += step){ var lim = limit(x), swell = .5 + .5 * Math.sin(x / (step * 1.55) + i * 2.3 + 1); pts.push([x, lim + (H - lim) * (L[1] + (swell * .6 + rd() * .4) * .3)]); }
    var d = 'M' + fx(pts[0][0]) + ' ' + fx(pts[0][1]);
    for(var j = 1; j < pts.length - 1; j++){ var p = pts[j], n = pts[j + 1]; d += ' Q' + fx(p[0]) + ' ' + fx(p[1]) + ' ' + fx((p[0] + n[0]) / 2) + ' ' + fx((p[1] + n[1]) / 2); }
    out += '<path d="' + d + ' L' + (W + step * 3) + ' ' + (H + 20) + ' L' + (-step * 2) + ' ' + (H + 20) + 'Z" style="fill:var(--k' + (i + 1) + ')"/>';
  });
  svg.setAttribute('viewBox', '0 0 ' + W + ' ' + H);
  svg.innerHTML = out + '</g>';
}

/* ---------- navigation ---------- */
var PLACES = {home:'Home', mail:'Mail', apply:'Auto Apply', money:'Transactions', resume:'Resume'};
function go(p){
  closeAll(); hideTip(); S.place = p; S.q = ''; render(); $('scroll').scrollTop = 0; onScroll();
  var t = (phone() ? $('tabs') : $('nav')).querySelector('[aria-current="page"]'); if(t) t.focus({preventScroll:true});
}
function toggleTheme(){ S.theme = S.theme === 'dark' ? 'light' : 'dark'; applyLook(); render(); }
function chrome(){
  var n = S.state === 'needs' ? DB.stops.length : 0;
  add(clear($('stop')), [h('div.lights', {'aria-hidden':'true'}, h('i'), h('i'), h('i')),
    ibtn(S.mini ? 'Expand sidebar' : 'Collapse sidebar', 'side', function(){ S.mini = !S.mini; setDevice(); render(); }, {'data-f':'mini'})]);
  function count(p){ return p === 'money' ? n : 0; }
  function item(p){
    var c = count(p);
    return h('button.nav', {'aria-current':S.place === p ? 'page' : null, 'data-f':'nav-' + p, title:S.mini ? PLACES[p] : null, 'aria-label':PLACES[p] + (c ? ', ' + c + ' waiting' : ''), onclick:function(){ go(p); }},
      p === 'home' ? icon('home') : tile(p), h('span.lbl', {text:PLACES[p]}), c ? h('span.n', {text:String(c), 'aria-hidden':'true'}) : null);
  }
  add(clear($('nav')), ['home','mail','apply','money','resume'].map(item));
  var tl = S.theme === 'dark' ? 'Light mode' : 'Dark mode', ic = S.theme === 'dark' ? 'today' : 'moon';
  add(clear($('foot')), [h('button.nav', {'data-f':'theme', 'aria-label':tl, title:S.mini ? tl : null, onclick:toggleTheme}, icon(ic), h('span.lbl', {text:tl})),
    h('button.nav', {'data-f':'nav-settings', 'aria-label':'Settings', title:S.mini ? 'Settings' : null, onclick:function(){ openSettings(); }}, icon('settings'), h('span.lbl', {text:'Settings'})),
    h('div.sample', {text:'Sample data'})]);
  var tabs = clear($('tabs'));
  ['home','mail','apply','money'].forEach(function(p){
    tabs.appendChild(h('button', {'aria-current':S.place === p ? 'page' : null, 'data-f':'tab-' + p, onclick:function(){ go(p); }}, icon(p), h('span', {text:PLACES[p]})));
  });
  tabs.appendChild(h('button', {'data-f':'tab-more', onclick:function(){ menuBox('More', [['Resume', 'resume', function(){ go('resume'); }], [tl, ic, toggleTheme], ['Settings', 'settings', function(){ openSettings(); }]]); }}, icon('more'), h('span', {text:'More'})));
}
function onScroll(){
  var sc = $('scroll');
  sc.classList.toggle('under', sc.scrollTop > 2);
  hideTip();
}

/* redraws what is shown, keeping scroll and focus */
function render(){
  var a = document.activeElement, key = a && a.getAttribute && a.getAttribute('data-f'), caret = a && a.selectionStart != null ? a.selectionStart : null;
  var sc = $('scroll'), top = sc.scrollTop, inner = {};
  by('[data-keep]', $('col')).forEach(function(e){ inner[e.getAttribute('data-keep')] = e.scrollTop; });
  hideTip();
  MONTHLY = monthlySet();
  writeHash(); drawReview(); chrome();
  var bin = clear($('band').querySelector('.bin'));
  add(bin, header());
  renderBody();
  stack.slice().forEach(function(l){ l.draw(l); });
  paintBand();
  sc.scrollTop = top;
  by('.seg.places').forEach(function(seg){ var on = seg.querySelector('[aria-selected="true"]'); if(on) seg.scrollLeft = on.offsetLeft + on.offsetWidth - seg.clientWidth + 4; });
  by('[data-keep]', $('col')).forEach(function(e){ e.scrollTop = inner[e.getAttribute('data-keep')] || 0; });
  onScroll(); placeToasts();
  if(key && (!document.activeElement || document.activeElement === document.body || !document.activeElement.isConnected)){
    if(!focusKey(key) && !stack.length){
      var row = S.place !== 'money' ? null : S.tab === 'tx' ? 'row-' + S.sel : S.tab === 'analysis' ? 'm-' + S.psel : null;
      if(!(row && focusKey(row))) focusKey('tab-' + S.tab, true);
    }
    var now = document.activeElement;
    if(caret != null && now && now.setSelectionRange) try{ now.setSelectionRange(caret, caret); }catch(e){}
  }
}

/* ---------- keyboard ---------- */
function typing(t){ return t && (/^(INPUT|TEXTAREA|SELECT)$/.test(t.tagName)); }
function onKey(e){
  var top = stack[stack.length - 1], t = e.target;
  if(e.key === 'Escape'){
    if(typing(t)){ e.preventDefault(); if(t.id === 'q'){ if(S.q) clearSearch(); else t.blur(); return; }
      if(t.getAttribute('data-f') === 'rename'){ S.renaming = false; t.value = t.defaultValue; t.blur(); render(); if(!top) focusKey('rename-btn'); return; }
      t.blur(); if(top && top.node.isConnected) top.node.focus({preventScroll:true}); return; }
    if(top){ e.preventDefault(); closeLayer(top); }
    else if(pageEscape()) e.preventDefault();
    return;
  }
  if(e.key === 'Tab' && top){
    var f = by('button, input, select, textarea, summary, [tabindex="0"]', top.node).concat(by('button', $('toasts'))).filter(function(x){ return !x.disabled && x.getClientRects().length && x.tabIndex >= 0; });
    if(!f.length) return;
    var i = f.indexOf(document.activeElement), next = e.shiftKey ? (i <= 0 ? f.length - 1 : i - 1) : (i + 1) % f.length;
    e.preventDefault(); f[next].focus();
    return;
  }
  if(!top){
    if(e.key === '/' && !typing(t)){ e.preventDefault(); openSearch(); }
    else if(!typing(t) && !e.metaKey && !e.ctrlKey) pageKey(e);
    return;
  }
  if(e.key === 'Enter' && !e.defaultPrevented){
    if(t.tagName === 'BUTTON' || t.tagName === 'A' || t.tagName === 'SUMMARY' || (t.tagName === 'TEXTAREA' && !(e.metaKey || e.ctrlKey))) return;
    if(t.tagName === 'TEXTAREA'){ e.preventDefault(); t.blur(); }
    var m = top.node.querySelector('[data-main]');
    if(m && !m.disabled){ e.preventDefault(); m.click(); }
    return;
  }
  if(!typing(t) && !e.metaKey && !e.ctrlKey && top.step && !t.closest('[role="radiogroup"]')){
    if(e.key === 'j' || e.key === 'ArrowRight' || e.key === 'ArrowDown' && e.altKey){ e.preventDefault(); top.step(1); }
    if(e.key === 'k' || e.key === 'ArrowLeft'){ e.preventDefault(); top.step(-1); }
  }
}

/* ---------- start ---------- */
var ticker = null;
function loadData(){
  DB = makeData();
  DB.cats.forEach(function(c){ var l = LOOK[c.name] || ['grey','star']; c.color = l[0]; c.icon = l[1]; });
  if(S.state === 'needs') DB.stops = makeStops();
  if(S.state === 'first') prepareArriving();
  if(S.state === 'empty'){
    DB.fromMail = false; DB.tx = []; DB.accounts = []; DB.passwords = {}; DB.cover = {};
    DB.senders.forEach(function(s){ s.on = false; });
  }
}
function reset(){
  closeAll(); clear($('toasts'));
  clearInterval(ticker); ticker = null;
  S.q = ''; S.month = S.tmonth = '2026-11'; S.fcat = S.facct = S.fdir = S.fpayee = S.from = S.to = ''; S.sel = S.psel = null; S.checked = {}; S.limit = 150; S.place = 'money'; S.renaming = false;
  S.bday = null; S.an = {kind:'6', span:null}; S.anAcct = ''; S.anView = 'flow';
  loadData();
  if(S.state === 'first') startArriving();
  render(); $('scroll').scrollTop = 0; onScroll();
}
function start(){
  document.documentElement.setAttribute('data-tod', 'day');
  readHash(); applyLook(); loadData(); drawReview(); setDevice();
  $('scroll').addEventListener('scroll', onScroll, {passive:true});
  document.addEventListener('keydown', onKey);
  document.addEventListener('pointerdown', function(){ pressed = true; }, true);
  ['pointerup','pointercancel'].forEach(function(e){ document.addEventListener(e, function(){ pressed = false; }, true); });
  /* after a dialog opens or acts, presses are ignored for a moment, so a double press cannot reach what moved under it */
  $('layers').addEventListener('click', function(e){
    if(Date.now() - acted < 400){ e.stopPropagation(); e.preventDefault(); return; }
    if(e.target.closest('[data-acts]')) acted = Date.now();
  }, true);
  if(S.state === 'first') startArriving();
  render();
  window.addEventListener('resize', function(){ setDevice(); render(); });
  window.addEventListener('hashchange', function(){ var was = S.state; closeAll(); readHash(); applyLook(); setDevice(); if(was !== S.state) reset(); else render(); });
  if(document.fonts) document.fonts.ready.then(paintBand);
}
