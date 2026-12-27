'use strict';
/* Shell: helpers, state, navigation, layers, toasts, the reviewer's bar. */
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
  today:'<circle cx="12" cy="12" r="4"/><path d="M12 3v2M12 19v2M3 12h2M19 12h2M5.6 5.6 7 7M17 17l1.4 1.4M5.6 18.4 7 17M17 7l1.4-1.4"/>',
  home:'<path d="M4 11 12 4l8 7M6 9.5V20h12V9.5"/>',
  mail:'<rect x="3" y="5.5" width="18" height="13" rx="2.5"/><path d="m4 8 8 6 8-6"/>',
  apply:'<path d="M20 4 3.5 11l6.5 2.5L12.5 20 20 4Z"/><path d="m10 13.5 4-4"/>',
  plus:'<path d="M12 5v14M5 12h14"/>', check:'<path d="m5 12.5 4.5 4.5L19 7.5"/>',
  alert:'<circle cx="12" cy="12" r="8.5"/><path d="M12 8v5M12 16.2v.1"/>',
  part:'<circle cx="12" cy="12" r="8.5"/><path d="M12 3.5v17a8.5 8.5 0 0 0 0-17Z" fill="currentColor"/>',
  chevron:'<path d="m9.5 5 7 7-7 7"/>', back:'<path d="m14.5 5-7 7 7 7"/>', close:'<path d="M6 6l12 12M18 6 6 18"/>',
  more:'<path d="M5 12h.1M12 12h.1M19 12h.1" stroke-width="3"/>',
  grip:'<path d="M9 7h.1M15 7h.1M9 12h.1M15 12h.1M9 17h.1M15 17h.1" stroke-width="2.5"/>',
  up:'<path d="m6 14 6-6 6 6"/>', down:'<path d="m6 10 6 6 6-6"/>',
  stop:'<rect x="7" y="7" width="10" height="10" rx="2"/>',
  side:'<rect x="3.5" y="5" width="17" height="14" rx="2.5"/><path d="M9.5 5v14"/>',
  moon:'<path d="M19 14.5A7.5 7.5 0 0 1 9.5 5a7.5 7.5 0 1 0 9.5 9.5Z"/>',
  q:'<path d="M9 9a3 3 0 1 1 4.5 2.6c-1 .6-1.500 1.200-1.500 2.400M12 17.500v.1"/>',
  eye:'<path d="M2.5 12S6 5.500 12 5.500 21.500 12 21.500 12 18 18.500 12 18.500 2.5 12 2.5 12Z"/><circle cx="12" cy="12" r="2.800"/>',
  shield:'<path d="M12 3.500 19 6v5.500c0 4.500-3 7.500-7 9-4-1.500-7-4.500-7-9V6Z"/>',
  warn:'<path d="M12 4 21 19.500H3Z"/><path d="M12 10v4M12 16.800v.1"/>',
  pause:'<path d="M9 6v12M15 6v12"/>',
  ban:'<circle cx="12" cy="12" r="8.500"/><path d="m6 6 12 12"/>',
  clock:'<circle cx="12" cy="12" r="8.500"/><path d="M12 7.500V12l3 2"/>',
  fork:'<path d="M12 21v-7M12 14 6 8V4M12 14l6-6V4M3.500 6.500 6 4l2.500 2.500M15.500 6.500 18 4l2.500 2.500"/>',
  copy:'<rect x="8.500" y="8.500" width="11" height="11" rx="2"/><path d="M15.500 5.500h-8a2 2 0 0 0-2 2v8"/>',
  star:'<path d="m12 4 2.400 5 5.600.700-4.100 3.800 1.100 5.500L12 16.300 7 19l1.100-5.500L4 9.700 9.600 9Z"/>',
  filter:'<path d="M4 6h16M7 12h10M10 18h4"/>',
  search:'<circle cx="11" cy="11" r="6"/><path d="m20 20-4.5-4.5"/>',
  gear:'<circle cx="12" cy="12" r="3"/><path d="M12 3.5v2.500M12 18v2.500M3.500 12H6M18 12h2.500M6 6l1.800 1.800M16.200 16.200 18 18M6 18l1.800-1.800M16.200 7.800 18 6"/>',
  again:'<path d="M5 12a7 7 0 1 0 2.2-5.1M5 4v4h4"/>'
};
function icon(n){
  var s = document.createElement('span'); s.style.display = 'contents'; s.setAttribute('aria-hidden','true');
  s.innerHTML = '<svg viewBox="0 0 24 24">' + P[n] + '</svg>'; return s;
}
function tile(n){ return h('span.tile.' + n, {'aria-hidden':'true'}, icon(n === 'home' ? 'home' : n)); }
function btn(text, run, cls, attrs){ return h('button.btn' + (cls || ''), Object.assign({text:text, 'data-f':'b-' + slug(text), onclick:run}, attrs || {})); }
function ibtn(label, ic, run, attrs){ return h('button.ibtn', Object.assign({'aria-label':label, title:label, onclick:run, 'data-f':'i-' + slug(label)}, attrs || {}), icon(ic)); }

/* ---------- state ---------- */
var S = {device:'mac', theme:'light', data:'sample', view:'apply', job:null, section:'job', q:'', group:'stage', stage:null, day:null, week:0, sort:null, cf:{}, cols:[], fold:{}, follow:true, mix:'apart', ask:'asks', codes:true, speed:1,
  picked:{}, open:{}, page:{}, paused:false, drafts:{}, mini:false, scroll:{}, dragging:false, thinking:{}};
var JOBS = [], MAILS = [];
function find(id){ return JOBS.filter(function(j){ return j.id === id; })[0]; }
function stageOf(j){
  var r = replied(j), m = maybeMail(j);
  if(r && r.t === 'asks') return 'needs';
  /* the second choice on trial: whether a suggested mail also waits under Needs you */
  if(m && j.kind === 'applied' && (S.ask === 'all' || S.ask === 'asks' && m.reply.t === 'asks')) return 'needs';
  return KINDS[j.kind].group;
}
function waitingList(){ return inStage('needs').sort(function(a, b){ return a.ts - b.ts; }); }
function inStage(s){ return JOBS.filter(function(j){ return stageOf(j) === s; }); }
function queue(){ return JOBS.filter(function(j){ return j.kind === 'queued'; }); }
function running(){ return JOBS.filter(function(j){ return j.kind === 'running'; })[0]; }
function label(j){ return j.read || j.named ? j.title : j.host.replace('www.','') + ' ' + shortPath(j); }
function fullLabel(j){ return j.read || j.named ? j.title + ' at ' + j.company : label(j); }
function shortPath(j){ var m = j.path.match(/(\d{4,})$/) || j.path.match(/id=([\w-]+)/); return m ? 'job ' + m[1] : j.path; }
/* puts a job at the end of the given group, which is also its order there */
function moveTo(j, kind, front){
  JOBS.splice(JOBS.indexOf(j), 1); j.kind = kind;
  var first = -1, last = -1;
  JOBS.forEach(function(x, i){ if(KINDS[x.kind].group === KINDS[kind].group){ if(first < 0) first = i; last = i; } });
  JOBS.splice(front ? (first < 0 ? 0 : first) : (last < 0 ? JOBS.length : last + 1), 0, j);
}
function touch(j){ stamp(j, 0, NOW); }
function clock(){ return hhmm(NOW); }
/* a copy of the lists, to put them back */
function snapshot(){
  var list = JOBS.slice(), props = list.map(function(j){ return {kind:j.kind, at:j.at, ts:j.ts, day:j.day, min:j.min}; });
  return function(){ JOBS.length = 0; list.forEach(function(j, i){ if(j.kind !== 'running') Object.assign(j, props[i]); JOBS.push(j); }); refresh(); };
}

/* ---------- hash ---------- */
var writing = false;
function readHash(){
  var q = new URLSearchParams(location.hash.slice(1));
  S.device = q.get('device') === 'phone' ? 'phone' : 'mac';
  S.theme = q.get('theme') === 'dark' ? 'dark' : q.get('theme') === 'light' ? 'light' : (window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light');
  S.data = q.get('data') === 'none' ? 'none' : 'sample';
  S.speed = Math.max(.1, Math.min(60, Number(q.get('speed')) || 1));
  var v = (q.get('view') || 'apply').split('/');
  S.view = ['apply','home','mail','job'].indexOf(v[0]) >= 0 ? v[0] : 'apply';
  S.liveAtStart = v[0] === 'live' || q.get('live') === '1';
  S.job = v[1] || null; S.section = v[2] || 'job';
  S.group = ['date','none'].indexOf(q.get('group')) >= 0 ? q.get('group') : 'stage';
  S.stage = ['ready','queued','needs','applied','over'].indexOf(q.get('stage')) >= 0 ? q.get('stage') : null;
  S.cols = (q.get('cols') || '').split(',').filter(Boolean);
  var sr = (q.get('sort') || '').split(':'); S.sort = sr[1] ? {col:sr[0], dir:Number(sr[1])} : null;
  S.day = q.get('day') != null ? Number(q.get('day')) : null;
  if(S.day !== null) S.week = Math.max(0, Math.floor((S.day + 3) / 7));
  S.follow = q.get('follow') !== '0';
  S.mix = q.get('mix') === 'one' ? 'one' : 'apart';
  S.ask = ['window','all'].indexOf(q.get('ask')) >= 0 ? q.get('ask') : 'asks';
  S.openAtStart = q.get('open'); S.addAtStart = q.get('add');
}
function writeHash(){
  var q = ['device=' + S.device, 'theme=' + S.theme, 'view=' + S.view + (S.view === 'job' ? '/' + S.job + '/' + S.section : '')];
  if(S.data !== 'sample') q.push('data=' + S.data);
  if(S.group !== 'stage') q.push('group=' + S.group);
  if(S.stage) q.push('stage=' + S.stage);
  if(S.cols.length) q.push('cols=' + S.cols.join(','));
  if(S.sort) q.push('sort=' + S.sort.col + ':' + S.sort.dir);
  if(S.day !== null) q.push('day=' + S.day);
  if(!S.follow) q.push('follow=0');
  if(S.mix !== 'apart') q.push('mix=' + S.mix);
  if(S.ask !== 'asks') q.push('ask=' + S.ask);
  if(S.speed !== 1) q.push('speed=' + S.speed);
  var t = '#' + q.join('&');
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
function rseg(label, options, value, set){
  return h('div.rg', {role:'group', 'aria-label':label}, h('span.rl', {text:label}), options.map(function(o){
    return h('button.rb', {'aria-pressed':String(o[0] === value), text:o[1], 'data-f':'r-' + slug(label) + '-' + o[0], onclick:function(){ set(o[0]); }});
  }));
}
function drawReview(){
  var real = window.innerWidth < 700, bar = clear($('review'));
  function redo(){ applyLook(); drawReview(); setDevice(); refresh(); }
  var adding = stack.some(function(l){ return /\badd\b/.test(l.cls); });
  var rows = [h('div.rr'), h('div.rr')];
  add(bar, rows);
  add(rows[1], [h('b.rname', {text:'Choose'}),
    rseg('A. Mails', [['apart','Apart (recommended)'],['one','In the chat']], S.mix, function(v){ S.mix = v; refresh(); }),
    rseg('B. Unsure mail', [['window','Job only'],['all','Needs you'],['asks','Needs you if it asks (recommended)']], S.ask, function(v){ S.ask = v; refresh(); }),
    h('label.rg', null, h('span.rl', {text:'Show me'}), h('select.rsel', {'aria-label':'Show me', 'data-f':'r-show', onchange:function(e){ var v = e.target.value; e.target.value = ''; showMe(v); }},
      [['','Pick a case']].concat(CASES.map(function(c){ return [c[0], c[1]]; })).map(function(o){ return h('option', {value:o[0], text:o[1]}); })))]);
  add(rows[0], [h('b.rname', {text:'Prototype'}),
    !real && rseg('Device', [['mac','Mac'],['phone','Phone']], S.device, function(v){ closeAll(); S.device = v; redo(); }),
    real ? btn(S.theme === 'dark' ? 'Light' : 'Dark', function(){ S.theme = S.theme === 'dark' ? 'light' : 'dark'; redo(); })
      : rseg('Theme', [['light','Light'],['dark','Dark']], S.theme, function(v){ S.theme = v; redo(); }),
    (!real || adding) && h('button.rb', {text:'Example links', 'data-f':'r-examples', onclick:putExamples}),
    !(real && adding) && h('label.rg', null, h('span.rl', {text:'Jobs'}), h('select.rsel', {'aria-label':'Sample jobs', 'data-f':'r-data', onchange:function(e){ S.data = e.target.value; reset(); }},
      [['sample','200'],['none','None']].map(function(o){ var x = h('option', {value:o[0], text:o[1]}); if(o[0] === S.data) x.selected = true; return x; }))),
    rseg('Replies', [[true,'On'],[false,'Off']], S.follow, setFollow),
    h('button.rb', {text:'Mail arrives', title:'Trey Research writes that it has the application', 'data-f':'r-mail', onclick:mailArrives}),
    h('span.grow'),
    !(real && adding) && h('button.rb.go', {text:'Run a job', 'data-f':'r-run', onclick:runOne}),
    h('button.rb', {'aria-label':'Start over', title:'Start over', 'data-f':'r-reset', onclick:function(){ reset(); toast('Started over.'); }}, real ? icon('again') : 'Start over')]);
}

/* ---------- toast ---------- */
/* bottom centre of the content, above whatever is fixed there: the small bar, the tabs, a sheet's footer */
function placeToasts(){
  var box = $('toasts'), d = $('device').getBoundingClientRect(), top = d.bottom, sheet = stack[stack.length - 1];
  var over = phone() && sheet ? [sheet.node.querySelector('.mf')] : [$('nowbar'), phone() && $('tabs'), $('fab')];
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
var stack = [];
function syncInert(){
  $('app').inert = stack.length > 0;
  stack.forEach(function(l, i){ l.node.inert = l.scrim.inert = i < stack.length - 1; });
}
function openLayer(cls, name, draw){
  var a = document.activeElement;
  var l = {back:a && a.getAttribute('data-f'), draw:draw, cls:cls};
  l.scrim = h('div.scrim', {onclick:function(){ closeLayer(l); }});
  l.node = h('div.dialog.' + cls.split(' ').join('.'), {role:'dialog', 'aria-modal':'true', 'aria-label':name, tabindex:'-1'});
  add($('layers'), [l.scrim, l.node]);
  stack.push(l); syncInert();
  draw(l);
  placeToasts();
  if(/\badd\b/.test(cls)) drawReview();
  return l;
}
function closeLayer(l){
  var i = stack.indexOf(l); if(i < 0) return;
  stack.splice(i, 1); l.node.remove(); l.scrim.remove(); syncInert();
  if(/\badd\b/.test(l.cls)) drawReview();
  placeToasts();
  if(!stack.length || l.back) focusKey(l.back, true);
}
function closeAll(){ while(stack.length) closeLayer(stack[stack.length - 1]); }
function focusKey(key, fallback){
  if(!key) return;
  var root = stack.length ? stack[stack.length - 1].node : $('device');
  var el = by('[data-f="' + key + '"]', root)[0] || (root !== $('device') ? null : by('[data-f="' + key + '"]', $('review'))[0] || by('[data-f="' + key + '"]')[0]);
  if(el && !el.disabled) el.focus({preventScroll:true});
  else if(fallback){ var alt = stack.length ? root : $('nav').querySelector('[aria-current]') || $('tabs').querySelector('[aria-current]'); if(alt) alt.focus({preventScroll:true}); }
}
function sheetSwipe(l, handles){
  var y = null;
  handles.forEach(function(el){
    el.addEventListener('pointerdown', function(e){ if(!phone() || e.target.closest('button')) return; y = e.clientY; el.setPointerCapture(e.pointerId); });
    el.addEventListener('pointermove', function(e){ if(y !== null) l.node.style.transform = 'translateY(' + Math.max(0, e.clientY - y) + 'px)'; });
    el.addEventListener('pointerup', function(e){ if(y === null) return; var d = e.clientY - y; y = null; if(d > 100) closeLayer(l); else l.node.style.transform = ''; });
    el.addEventListener('pointercancel', function(){ y = null; l.node.style.transform = ''; });
  });
}
function confirmBox(title, text, yes, run){
  openLayer('confirm', title, function(l){
    add(clear(l.node), [h('h2', {text:title}), h('p', {text:text}), h('div.actions', null,
      btn('Cancel', function(){ closeLayer(l); }),
      btn(yes, function(){ closeLayer(l); run(); }, '.primary'))]);
    l.node.querySelector('button').focus();
  });
}
function menuBox(title, rows){
  openLayer('menu', title, function(l){
    add(clear(l.node), rows.map(function(r){ return h('button.nav', {onclick:function(){ closeLayer(l); r[2](); }}, icon(r[1]), h('span.lbl', {text:r[0]})); }));
    l.node.querySelector('button').focus();
  });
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
var SCREENS = {home:'Home', mail:'Mail', apply:'Auto Apply'};
function waiting(){ return inStage('needs'); }
function place(){ return S.view === 'job' ? 'apply' : S.view; }
function go(view, job, section){
  closeAll();
  S.scroll[S.view] = $('scroll').scrollTop;
  var from = S.view;
  if(view === 'job' && from !== 'job') S.from = from;
  S.view = view; S.job = job || null; S.section = section || 'job';
  refresh();
  $('scroll').scrollTop = view === 'job' ? 0 : S.scroll[view] || 0;
  onScroll();
  var t = $('band').querySelector('.backb') || (phone() ? $('tabs') : $('nav')).querySelector('[aria-current="page"]');
  if(t) t.focus({preventScroll:true});
}
function goBack(){ go(S.from || 'apply'); }
function toggleTheme(){ S.theme = S.theme === 'dark' ? 'light' : 'dark'; applyLook(); refresh(); }
function chrome(){
  var top = clear($('stop')), here = place(), n = waiting().length;
  add(top, [h('div.lights', {'aria-hidden':'true'}, h('i'), h('i'), h('i')),
    ibtn(S.mini ? 'Expand sidebar' : 'Collapse sidebar', 'side', function(){ S.mini = !S.mini; setDevice(); refresh(); }, {'data-f':'mini'})]);
  function item(p, count){
    return h('button.nav', {'aria-current':here === p ? 'page' : null, 'data-f':'nav-' + p, title:S.mini ? SCREENS[p] : null, 'aria-label':SCREENS[p] + (count ? ', ' + count + ' waiting' : ''), onclick:function(){ go(p); }},
      p === 'home' ? icon('home') : tile(p), h('span.lbl', {text:SCREENS[p]}), count ? h('span.n', {text:String(count), 'aria-hidden':'true'}) : null);
  }
  add(clear($('nav')), [item('home', n), item('mail', 0), item('apply', n)]);
  var tl = S.theme === 'dark' ? 'Light mode' : 'Dark mode';
  add(clear($('foot')), [h('button.nav', {'data-f':'theme', title:S.mini ? tl : null, 'aria-label':tl, onclick:toggleTheme}, icon(S.theme === 'dark' ? 'today' : 'moon'), h('span.lbl', {text:tl})),
    h('button.nav', {'data-f':'settings', title:S.mini ? 'Settings' : null, 'aria-label':'Settings', 'aria-haspopup':'dialog', onclick:openSettings}, icon('gear'), h('span.lbl', {text:'Settings'})), h('div.sample', {text:'Sample data'})]);
  var tabs = clear($('tabs'));
  ['home','mail','apply'].forEach(function(p){
    tabs.appendChild(h('button', {'aria-current':here === p ? 'page' : null, 'data-f':'tab-' + p, onclick:function(){ go(p); }}, icon(p), h('span', {text:SCREENS[p]})));
  });
  tabs.appendChild(h('button', {'data-f':'tab-more', onclick:function(){ menuBox('More', [[tl, S.theme === 'dark' ? 'today' : 'moon', toggleTheme], ['Settings', 'gear', openSettings]]); }}, icon('more'), h('span', {text:'More'})));
}
function headBar(title, count, tools, back){
  return h('div.head', null, back && h('button.ibtn.backb', {'aria-label':'Back', title:'Back', 'data-f':'back', onclick:goBack}, icon('back')),
    h('h1', {text:title}), count && h('span.count', {text:count}), tools && h('div.tools', null, tools));
}
var lastTop = 0;
function onScroll(){
  var t = $('scroll').scrollTop, f = $('fab');
  $('scroll').classList.toggle('under', t > 2);
  if(f && Math.abs(t - lastTop) > 4){ f.classList.toggle('away', t > lastTop && t > 40); lastTop = t; }
}
/* on the phone, Add links sits above the tabs and leaves while going down the page */
function drawFab(){
  var old = $('fab'), show = phone() && S.view === 'apply' && JOBS.length;
  if(old) old.remove();
  if(show) $('main').appendChild(h('button.btn.fab' + (inStage('needs').length ? '' : '.primary'), {id:'fab', 'data-f':'add', onclick:openAdd}, icon('plus'), 'Add links'));
}

/* redraws what is shown, keeping scroll, focus and the caret */
function refresh(){
  if(S.dragging){ S.stale = true; return; }
  var a = document.activeElement, key = a && a.getAttribute && a.getAttribute('data-f'), sel = a && a.selectionStart != null ? [a.selectionStart, a.selectionEnd] : null;
  var sc = $('scroll'), top = sc.scrollTop, wide = $('tbody'), left = wide ? wide.scrollLeft : 0;
  var inner = stack.map(function(l){ var m = l.node.querySelector('.mbody'); return m ? m.scrollTop : 0; });
  writeHash();
  drawReview(); chrome();
  var col = clear($('col')), bin = clear($('band').querySelector('.bin'));
  $('device').setAttribute('data-view', S.view);
  var out = VIEWS[S.view]();
  add(bin, out.head); add(col, out.body);
  if(phone()) col.appendChild(h('div.sample', {text:'Sample data'}));
  drawNow(); drawFab();
  stack.slice().forEach(function(l, i){ l.draw(l, true); var m = l.node.querySelector('.mbody'); if(m) m.scrollTop = inner[i]; });
  paintBand();
  sc.scrollTop = top; onScroll(); placeToasts();
  wide = $('tbody'); if(wide){ wide.scrollLeft = left; syncHead(); }
  if(key && (!document.activeElement || document.activeElement === document.body || !document.activeElement.isConnected)){
    focusKey(key);
    var now = document.activeElement;
    if(sel && now && now.setSelectionRange && now.tagName !== 'BUTTON') try{ now.setSelectionRange(sel[0], sel[1]); }catch(e){}
  }
}

var VIEWS = {
  home:function(){
    var need = waiting(), r = running();
    var body = [];
    if(need.length) body.push(h('section', {'aria-label':'Waiting for you'}, h('div.sh', null, h('h2', {text:'Waiting for you'}), need.length > 4 && h('button.link', {text:'Show all ' + need.length, 'data-f':'home-all', onclick:function(){ clearFilters(); S.stage = 'needs'; go('apply'); }})),
      h('div.surface', null, waitingList().slice(0,4).map(function(j){
        return h('div.item', null, h('div.row', null, h('span.lead', null, tile('apply')),
          h('button.hit', {'data-f':'home-' + j.id, 'aria-haspopup':'dialog', onclick:function(){ openJob(j.id); }}, h('span.txt', null, h('span.ti', {text:fullLabel(j)}), h('span.sub', {text:story(j)})), !phone() && h('span.meta', {text:j.at}))));
      }))));
    var n = JOBS.filter(function(j){ return j.kind === 'applied'; }).length;
    body.push(h('section', {'aria-label':'Auto Apply'}, h('div.sh', null, h('h2', {text:'Auto Apply'}), h('button.link', {text:'Open', 'data-f':'home-open', onclick:function(){ go('apply'); }})),
      h('p.quiet', {text:n + ' applied, ' + queue().length + ' queued, ' + (r ? '1 applying now' : 'nothing applying now') + '.'})));
    body.push(h('section', {'aria-label':'New mail'}, h('div.sh', null, h('h2', {text:'New mail'}), h('button.link', {text:'Open Mail', 'data-f':'home-mail', onclick:function(){ go('mail'); }})), MAILS.filter(function(m){ return m.unread; }).map(mailRow),
      !MAILS.filter(function(m){ return m.unread; }).length && h('p.quiet', {text:'No new mail.'})));
    return {head:headBar('Thursday, 24 December', need.length ? need.length + ' waiting' : ''), body:body};
  },
  mail:function(){
    return {head:headBar('Mail', MAILS.filter(function(m){ return m.unread; }).length + ' unread'), body:h('section', {'aria-label':'Inbox'}, MAILS.map(mailRow))};
  }
};
function mailRow(m){
  return h('div.item' + (m.unread ? '.unread' : ''), null, h('div.row', null, h('span.lead', null, m.unread && h('span.dot', {'aria-hidden':'true'})),
    h('button.hit', {'data-f':'mail-' + m.id, 'aria-haspopup':'dialog', onclick:function(){ openMail(m); }},
      m.unread && h('span.sr', {text:'Unread. '}), h('span.txt', null, h('span.ti', {text:m.from}), h('span.sub', {text:m.subject})), h('span.meta', {text:m.at}))));
}
function openMail(m){
  m.unread = false; refresh();
  openLayer('modal', 'Mail', function(l){
    var bodyEl = h('div.mbody', null, h('div.mc', null, h('h2', {text:m.subject}), h('p.sub', {text:m.from + ', ' + m.address + ' · ' + m.at}), m.body.map(function(p){ return h('p', {text:p}); })));
    var grab = h('div.grab', {'aria-hidden':'true'}), hd = h('header.mh', null, tile('mail'), h('b', {text:'Mail'}), h('span.pos'), ibtn('Close', 'close', function(){ closeLayer(l); }));
    add(clear(l.node), [grab, hd, bodyEl, h('footer.mf', null, btn('Done', function(){ closeLayer(l); }, '.primary', {'data-main':true}))]);
    sheetSwipe(l, [grab, hd]);
  }).node.focus({preventScroll:true});
}

/* ---------- settings: Auto Apply's switches ---------- */
function openSettings(){
  closeAll();
  openLayer('modal', 'Settings', function(l){
    function row(name, line, on, set, key){
      return h('div.set', null, h('span.l', null, h('b', {text:name}), line && h('small', {text:line})),
        h('button.switch', {role:'switch', 'aria-checked':String(on), 'aria-label':name, 'data-f':key, onclick:set}));
    }
    var grab = h('div.grab', {'aria-hidden':'true'}), hd = h('header.mh', null, tile('apply'), h('b', {text:'Settings'}), h('span.pos'), ibtn('Close', 'close', function(){ closeLayer(l); }));
    add(clear(l.node), [grab, hd, h('div.mbody', null, h('div.mc', null, h('h2', {text:'Auto Apply'}), h('div.group', null,
      row('Pause', '', S.paused, togglePause, 'set-pause'),
      row('Get sign-up codes from Mail', 'Mail hands over the code a site has just sent you.', S.codes, function(){ S.codes = !S.codes; refresh(); }, 'set-codes'),
      row('Follow replies in Mail', 'Mail hands over mails about your applications for AI to read. Sender, subject, time and one sentence are kept.', S.follow, function(){ setFollow(!S.follow); }, 'set-follow')))),
      h('footer.mf', null, btn('Done', function(){ closeLayer(l); }, '.primary', {'data-main':true}))]);
    sheetSwipe(l, [grab, hd]);
  }).node.focus({preventScroll:true});
}
function setFollow(on){
  S.follow = on;
  if(on) settle();
  refresh();
}

/* ---------- mails that arrive ---------- */
function confirmation(){
  return {id:'m1', from:'Trey Research Careers', address:'careers@trey.example.com', subject:'Thank you for applying', at:clock(), ts:NOW, unread:true,
    line:'We have received your application for Data Engineer.', body:['Hi Sam,','We have received your application for Data Engineer. Our team reads every application and will write within two weeks.','Trey Research hiring team']};
}
/* "Did it go through?" settles itself once a mail says it arrived */
function settle(){
  var j = find('unclear'), m = MAILS.filter(function(x){ return x.id === 'm1'; })[0];
  if(!S.follow || !m || !j || j.kind !== 'unclear') return false;
  moveTo(j, 'applied'); touch(j); j.byMail = true; j.sent = sentFor(j); j.sent.words = m.line; delete j.sent.ref;
  j.mails = [m]; j.reply = {t:'received', line:'Their mail says it arrived: “' + m.line.replace(/\.$/, '') + '”'};
  j.timeline.push([j.at, 'Confirmed by mail']);
  toast('Trey Research confirmed it. Marked applied.');
  return true;
}
function mailArrives(){
  if(!find('unclear')) return;
  if(MAILS.some(function(x){ return x.id === 'm1'; })){ toast('That mail has already arrived. Press Start over to see it again.'); return; }
  MAILS.unshift(confirmation());
  if(!settle()) toast(S.follow ? 'A mail from Trey Research arrived.' : 'A mail from Trey Research arrived in Mail. Nothing else changed.');
  refresh();
}

/* ---------- ready-made cases, for the reviewer only ---------- */
var CASES = [
  ['running', 'A running job hears you', 'running', 'The apply link is here, just click it'],
  ['stopped', 'A stopped job goes first', 'stopped', 'The apply link is here, just click it'],
  ['sent', '"Mark it sent"', 'captcha', 'Mark it sent'],
  ['vague', 'An unclear message', 'stuck', 'hmm, the other one maybe'],
  ['again', '"Apply again" on a sent job', 'tries', 'Apply again'],
  ['mails', 'Mails and messages on one job', 'asks'],
  ['interview', 'Interview', 'applied'],
  ['offer', 'An offer', 'offer'],
  ['rejected', 'Rejected', 'rejected'],
  ['quiet', 'No reply in 30 days', 'silent'],
  ['maybe', 'A mail that fits several jobs', 'maybe'],
  ['maybe2', 'The same, and it asks something', 'maybe2'],
  ['through', 'Did it go through? (then Mail arrives)', 'unclear'],
  ['setting', 'The setting, as at first']
];
function showMe(v){
  var c = CASES.filter(function(x){ return x[0] === v; })[0]; if(!c) return;
  reset(); go('apply');
  if(v === 'setting'){ setFollow(false); openSettings(); return; }
  if(v !== 'sent' && v !== 'vague' && v !== 'stopped' && v !== 'running' && v !== 'again') S.follow = true;
  var j = c[2] === 'running' ? running() : find(c[2]);
  if(!j) return;
  if(c[3]) S.drafts['msg-' + j.id] = c[3];
  refresh();
  openJob(j.id);
  var at = stack[stack.length - 1].node.querySelector(c[3] ? '.compose' : '.mails, .maybe, .thread');
  if(at) at.scrollIntoView({block:c[3] ? 'end' : 'nearest'});
}

/* ---------- keyboard ---------- */
function typing(t){ return t && (/^(INPUT|TEXTAREA|SELECT)$/.test(t.tagName)); }
function onKey(e){
  var top = stack[stack.length - 1], t = e.target;
  if(e.key === 'Escape'){
    if(typing(t) && !(top && /\bpop\b/.test(top.cls))){ e.preventDefault(); t.blur(); if(top) top.node.focus({preventScroll:true}); return; }
    if(top){ e.preventDefault(); closeLayer(top); }
    else if(S.view === 'job'){ e.preventDefault(); goBack(); }
    return;
  }
  if(!top){
    if(S.view === 'apply' && !typing(t) && !e.metaKey && !e.ctrlKey && (e.key === 'j' || e.key === 'k')){
      var rows = by('#col .jmain'), here = t.closest('[data-id]'), at = rows.indexOf(here && here.querySelector('.jmain'));
      var next = rows[at < 0 ? 0 : Math.max(0, Math.min(rows.length - 1, at + (e.key === 'j' ? 1 : -1)))];
      if(next){ e.preventDefault(); next.focus(); next.scrollIntoView({block:'nearest'}); }
    }
    return;
  }
  if(e.key === 'Tab'){
    var f = by('button, input, select, textarea, summary', top.node).filter(function(x){ return !x.disabled && x.offsetParent !== null; });
    if(!f.length) return;
    var i = f.indexOf(document.activeElement);
    if(e.shiftKey && i <= 0){ e.preventDefault(); f[f.length - 1].focus(); }
    else if(!e.shiftKey && (i === f.length - 1 || i < 0)){ e.preventDefault(); f[0].focus(); }
    return;
  }
  if(e.key === 'Enter' && !e.defaultPrevented){
    var inField = typing(t);
    if(t.tagName === 'BUTTON' || t.tagName === 'SUMMARY' || (inField && t.tagName === 'TEXTAREA' && !(e.metaKey || e.ctrlKey))) return;
    var m = top.node.querySelector('[data-main]');
    if(m && !m.disabled){ e.preventDefault(); m.click(); }
    return;
  }
  if(!typing(t) && top.step && (e.key === 'j' || e.key === 'ArrowRight')){ e.preventDefault(); top.step(1); }
  if(!typing(t) && top.step && (e.key === 'k' || e.key === 'ArrowLeft')){ e.preventDefault(); top.step(-1); }
}

/* ---------- start ---------- */
function loadData(){
  SEQ = 0; NOW = 10 * 60 + 24;
  JOBS = S.data === 'none' ? [] : sampleJobs();
  JOBS.forEach(setAdded);
  MAILS = sampleMails();
  if(S.data === 'none') MAILS = [];
}
function reset(){
  closeAll(); clear($('toasts'));
  stopRun();
  S.picked = {}; S.open = {}; S.page = {}; S.paused = false; S.drafts = {}; S.thinking = {}; S.week = 0; S.fold = {}; S.group = 'stage'; S.sort = null; S.cols = []; clearFilters();
  if(S.view === 'job') S.view = 'apply';
  loadData();
  if(S.data !== 'none') startNext(true);
  refresh(); $('scroll').scrollTop = 0; onScroll();
}
function start(){
  readHash(); applyLook(); loadData(); drawReview(); setDevice();
  $('scroll').addEventListener('scroll', onScroll, {passive:true});
  document.addEventListener('keydown', onKey);
  /* after an action in a dialog, presses are ignored for a moment, so a double press cannot reach what moved under it */
  var acted = 0;
  $('layers').addEventListener('click', function(e){
    if(Date.now() - acted < 400){ e.stopPropagation(); e.preventDefault(); return; }
    if(e.target.closest('.mf [data-main], .quietacts button, .confirm .primary')) acted = Date.now();
  }, true);
  if(S.data !== 'none') startNext(true);
  refresh();
  if(S.openAtStart && find(S.openAtStart)) openJob(S.openAtStart);
  if(S.addAtStart) openAdd();
  if(S.liveAtStart) openLive();
  window.addEventListener('resize', function(){ setDevice(); refresh(); });
  window.addEventListener('hashchange', function(){ var d = S.data; closeAll(); readHash(); applyLook(); drawReview(); setDevice(); if(d !== S.data) reset(); else refresh(); });
  setInterval(tick, 200);
  if(document.fonts) document.fonts.ready.then(paintBand);
}
