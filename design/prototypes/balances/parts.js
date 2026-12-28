'use strict';
/* The pieces every place shares: category looks, faces, pills, charts, tooltip. */
var LOOK = {'Home and bills':['home','house'], 'Family':['family','heart'], 'Friends and others':['friends','people'],
  'Groceries':['grocery','basket'], 'Shopping':['shop','bag'], 'Eating out':['eat','food'], 'Travel and transport':['travel','car'],
  'Loans':['loan','bank'], 'Investments':['invest','rising'], 'Other':['grey','dots']};
var COLOURS = [['home','Blue'],['family','Orange'],['friends','Violet'],['grocery','Green'],['shop','Pink'],['eat','Ochre'],['travel','Teal'],['loan','Brick'],['invest','Indigo'],['grey','Grey']];
var ICONS = ['house','heart','people','basket','bag','food','car','bank','rising','dots','gift','book','plane','star','bolt'];
var STACK = ['Home and bills','Family','Friends and others','Groceries','Shopping','Eating out','Travel and transport'];

function catLook(name){
  if(name === 'Not sorted') return {color:'var(--cat-grey)', icon:'question'};
  var c = catInfo(name);
  return {color:'var(--cat-' + (c ? c.color : 'grey') + ')', icon:c ? c.icon : 'dots'};
}
function tint(el, name){ el.style.setProperty('--c', catLook(name).color); return el; }
function catTile(name, size){ return tint(h('span.ctile' + (size ? '.' + size : ''), {'aria-hidden':'true'}, icon(catLook(name).icon)), name); }
/* stacking order, bottom first: the fixed ones, then new ones, then Other and Not sorted */
function stackOrder(){
  var extra = allCats().filter(function(c){ return counts(c) && STACK.indexOf(c) < 0 && c !== 'Other'; });
  return STACK.filter(function(c){ return catInfo(c) && counts(c); }).concat(extra, catInfo('Other') && counts('Other') ? ['Other'] : [], ['Not sorted']);
}

/* ---------- faces ---------- */
var BANKISH = {emi:'bank', cemi:'card', intn:'bank', rd:'bank', sip:'rising', salary:'inn'};
function hue(id){ var n = 0; for(var i = 0; i < id.length; i++) n = (n * 31 + id.charCodeAt(i)) % 997; return [12, 38, 96, 150, 186, 215, 258, 292, 330][n % 9]; }
function initials(name){ var w = name.split(/\s+/); return (w[0].charAt(0) + (w.length > 1 ? w[w.length - 1].charAt(0) : '')).toUpperCase(); }
function face(pid, size){
  var el = h('span.face' + (size ? '.' + size : ''), {'aria-hidden':'true'});
  if(!pid){ el.className += ' glyph'; el.style.setProperty('--c', 'var(--cat-grey)'); add(el, icon('swap')); return el; }
  var p = DB.payees[pid];
  if(BANKISH[pid] || p.kind === 'bank'){
    el.className += ' glyph'; add(el, icon(BANKISH[pid] || 'bank'));
    el.style.setProperty('--c', pid === 'salary' || pid === 'intn' ? 'var(--money-in)' : catLook(p.cat).color);
  } else if(p.kind === 'shop'){ el.className += ' glyph'; add(el, icon(catLook(p.cat).icon)); el.style.setProperty('--c', catLook(p.cat).color); }
  else { el.className += ' person'; el.style.setProperty('--h', hue(p.id)); el.textContent = initials(p.name); }
  return el;
}
function txFace(t, size){ return face(t.dir === 'transfer' ? null : t.payee, size); }

/* a category pill; with a run it opens the picker */
function pill(t, run, key){
  if(t.dir === 'transfer') return h('span.pill.still', null, icon('swap'), h('span.pn', {text:'Transfer'}));
  if(t.dir === 'in' && !t.refund) return h('span.pill.still.in', null, icon('inn'), h('span.pn', {text:'Money in'}));
  var c = catOf(t);
  var el = h(run ? 'button.pill' : 'span.pill', run ? {'data-f':key || 'pill-' + t.id, 'aria-label':'Category: ' + c + '. Change', title:c, onclick:run} : {title:c},
    icon(catLook(c).icon), h('span.pn', {text:c}));
  return tint(el, c);
}
function payeePill(pid, run){
  var c = DB.payees[pid].cat;
  return tint(h('button.pill', {'data-f':'ppill-' + pid, 'aria-label':'Category: ' + c + '. Change', onclick:run}, icon(catLook(c).icon), h('span.pn', {text:c}), icon('down')), c);
}
function amountEl(t, cls){ return h('span.amt' + (t.dir === 'in' ? '.in' : '') + (t.dir === 'transfer' ? '.muted' : '') + (cls || ''), {text:amountText(t)}); }

/* ---------- tooltip ---------- */
function showTip(target, fill){
  var tip = $('ctip'); clear(tip); fill(tip); tip.hidden = false;
  var r = target.getBoundingClientRect(), w = tip.offsetWidth, hgt = tip.offsetHeight;
  var x = r.right + 8, y = r.top + 8;
  var edge = $('device').getBoundingClientRect();
  if(x + w > edge.right - 8) x = r.left - w - 8;
  if(x < edge.left + 8){ x = Math.max(edge.left + 8, Math.min(r.left + r.width / 2 - w / 2, edge.right - w - 8)); y = r.top - hgt - 8; }
  y = Math.max(edge.top + 8, Math.min(y, edge.bottom - hgt - 8));
  tip.style.left = x + 'px'; tip.style.top = y + 'px';
}
function hideTip(){ var t = $('ctip'); if(t) t.hidden = true; }
function hover(el, target, fill){
  el.addEventListener('pointerenter', function(e){ if(e.pointerType === 'mouse') showTip(target, fill); });
  el.addEventListener('focus', function(){ if(el.matches(':focus-visible')) showTip(target, fill); });
  el.addEventListener('pointerleave', hideTip); el.addEventListener('blur', hideTip);
}

/* ---------- charts ---------- */
function sv(tag, attrs){
  var el = document.createElementNS('http://www.w3.org/2000/svg', tag);
  for(var k in (attrs || {})){ if(k === 'text') el.textContent = attrs[k]; else if(attrs[k] != null) el.setAttribute(k, attrs[k]); }
  for(var i = 2; i < arguments.length; i++) if(arguments[i]) el.appendChild(arguments[i]);
  return el;
}
/* a rectangle with rounded top corners */
function topRound(x, y, w, hh, r){
  r = Math.max(0, Math.min(r, hh, w / 2));
  return 'M' + x + ' ' + (y + hh) + 'V' + (y + r) + 'Q' + x + ' ' + y + ' ' + (x + r) + ' ' + y + 'H' + (x + w - r) + 'Q' + (x + w) + ' ' + y + ' ' + (x + w) + ' ' + (y + r) + 'V' + (y + hh) + 'Z';
}
function press(el, run){
  el.addEventListener('click', run);
  el.addEventListener('keydown', function(e){ if(e.key === 'Enter' || e.key === ' '){ e.preventDefault(); e.stopPropagation(); run(); } });
}
/* small columns: values by month, the chosen one strong */
function miniColumns(o){
  var W = o.w, H = o.h, n = o.months.length, slot = W / n, bw = Math.min(o.bar || 22, slot - 4);
  var max = Math.max.apply(null, o.values.concat([1]));
  var base = H - (o.labels ? 20 : 1);
  var svg = sv('svg', {viewBox:'0 0 ' + W + ' ' + H, width:W, height:H, class:'chart', role:'group', 'aria-label':o.name});
  o.months.forEach(function(m, i){
    var v = o.values[i], hh = v > 0 ? Math.max(3, (base - (o.values_top || 2)) * v / max) : 2, x = slot * i + (slot - bw) / 2;
    var on = m === o.on, dec = o.part ? o.part(m) : m === '2026-12', word = o.partWord || 'partly in';
    var g = sv('g', {class:'col' + (on ? ' on' : '') + (dec ? ' part' : ''), tabindex:o.run ? '0' : null, role:o.run ? 'button' : 'img', 'data-f':o.key + '-' + m,
      'aria-label':monthFull(m) + ', ' + money(v) + (dec ? ', ' + word : ''), 'aria-pressed':o.run ? String(on) : null});
    var hit = sv('rect', {x:slot * i, y:0, width:slot, height:H, class:'hit-area'});
    add(g, hit);
    g.appendChild(sv('path', {d:topRound(x, base - hh, bw, hh, 4), class:'mark', style:'fill:' + o.color}));
    if(o.labels) g.appendChild(sv('text', {x:slot * i + slot / 2, y:H - 4, 'text-anchor':'middle', class:'mlabel', text:monthName(m, true)}));
    if(o.run) press(g, function(){ o.run(m); });
    hover(g, g, function(tip){ add(tip, [h('b', {text:money(v)}), h('div.tsub', {text:monthFull(m) + (dec ? ', ' + word : '')})]); });
    svg.appendChild(g);
  });
  return svg;
}
/* the main chart: a stacked column for each month */
function stackedChart(W, H, pick){
  var ms = months(), n = CHART.length, stats = {}, u = usual(S.month), order = stackOrder();
  var top = 24, base = H - 34, max = 1;
  CHART.forEach(function(m){ stats[m] = monthStats(m); max = Math.max(max, stats[m].spent); });
  if(u) max = Math.max(max, u.spent);
  var right = u ? 76 : 0, slot = (W - right) / n, bw = Math.round(Math.min(56, slot * .62));
  function sy(v){ return (base - top) * v / max; }
  var svg = sv('svg', {viewBox:'0 0 ' + W + ' ' + H, width:W, height:H, class:'chart big', role:'group', 'aria-label':'Spent in each month, by category'});
  var pat = sv('pattern', {id:'hatch', width:7, height:7, patternUnits:'userSpaceOnUse', patternTransform:'rotate(45)'}, sv('rect', {width:3, height:7, class:'hatch'}));
  svg.appendChild(sv('defs', null, pat));
  svg.appendChild(sv('line', {x1:0, x2:W, y1:base + .5, y2:base + .5, class:'grid'}));
  CHART.forEach(function(m, i){
    var s = stats[m], x = Math.round(slot * i + (slot - bw) / 2), y = base, on = m === S.month, dec = m === '2026-12', have = ms.indexOf(m) >= 0;
    var g = sv('g', {class:'col' + (on ? ' on' : '') + (dec ? ' part' : ''), tabindex:have ? '0' : null, role:have ? 'button' : 'img', 'data-f':'col-' + m, 'aria-pressed':have ? String(on) : null,
      'aria-label':monthFull(m) + (have ? ', spent ' + money(s.spent) + (dec ? ', partly in' : '') : ', no statements')});
    add(g, sv('rect', {x:slot * i + 1, y:0, width:slot - 2, height:H, rx:10, class:'hit-area'}));
    var parts = order.filter(function(c){ return (s.by[c] || 0) > 0; });
    var total = parts.reduce(function(a, c){ return a + s.by[c]; }, 0);
    var full = total ? sy(s.spent) : 0, acc = 0, marks = sv('g', {class:'stack'});
    parts.forEach(function(c, k){
      var hh = full * s.by[c] / total; acc += hh;
      var y0 = base - acc, gap = k ? 2 : 0, d = Math.max(.8, hh - gap);
      marks.appendChild(sv('path', {d:topRound(x, y0, bw, d, k === parts.length - 1 ? 5 : 0), style:'fill:' + catLook(c).color}));
      y = y0;
    });
    g.appendChild(marks);
    if(dec && total) g.appendChild(sv('path', {d:topRound(x, y, bw, base - y, 5), fill:'url(#hatch)'}));
    if(on && total) g.appendChild(sv('text', {x:x + bw / 2, y:Math.max(14, y - 8), 'text-anchor':'middle', class:'value', text:money(s.spent)}));
    g.appendChild(sv('text', {x:x + bw / 2, y:base + 17, 'text-anchor':'middle', class:'mlabel', text:monthName(m, true)}));
    if(dec) g.appendChild(sv('text', {x:x + bw / 2, y:base + 31, 'text-anchor':'middle', class:'mnote', text:slot < 50 ? 'part' : 'partly in'}));
    if(have){
      press(g, function(){ pick(m); });
      hover(g, g, function(tip){
        add(tip, [h('div.tsub', {text:monthFull(m) + (dec ? ', partly in' : '')}), h('b', {text:money(s.spent) + ' spent'})]);
        var rows = catRows(m).filter(function(r){ return r.amt > 0; }), more = rows.slice(4);
        rows.slice(0, 4).forEach(function(r){ add(tip, tint(h('div.trow2', null, h('i'), h('span', {text:r.name}), h('b', {text:money(r.amt)})), r.name)); });
        if(more.length) add(tip, h('div.trow2', null, h('i.none'), h('span', {text:plural(more.length, 'more category', 'more categories')}), h('b', {text:money(sum(more))})));
      });
    }
    svg.appendChild(g);
  });
  if(u){
    var uy = Math.round(base - sy(u.spent)) + .5;
    svg.appendChild(sv('line', {x1:0, x2:W - right + 6, y1:uy, y2:uy, class:'usual'}));
    svg.appendChild(sv('text', {x:W, y:uy - 2, 'text-anchor':'end', class:'ulabel', text:'Usual'}));
    svg.appendChild(sv('text', {x:W, y:uy + 14, 'text-anchor':'end', class:'ulabel strong', text:money(u.spent)}));
  }
  return svg;
}
