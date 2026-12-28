'use strict';
/* Analysis: what is changing over three months or more. One sheet, read from the top down, then
   what goes out every month. */

function anSpan(){ return S.an.span || spanFor(S.an.kind === 'custom' ? '6' : S.an.kind, lastOpen()); }
function setPeriod(kind, span, focus){
  S.an.kind = kind; S.an.span = span; render(); if(focus) focusKey(focus) || focusKey('kind-' + kind);
}
function chooseKind(kind){ setPeriod(kind, kind === 'custom' ? anSpan() : null, 'kind-' + kind); }
function goEvery(payee){
  if(payee) S.psel = payee;
  goTab('analysis');
  var at = $('every'); if(at) at.scrollIntoView({block:'start'});
  if(payee && phone()) openPayeeSheet(payee);
  else if(at) focusKey('m-' + S.psel);
}

/* ---------- the period ---------- */
function periodLabel(kind, span){
  if(kind !== 'fy') return phone() ? spanText(span).replace(/January|February|March|April|June|July|August|September|October|November|December/g, function(x){ return x.slice(0, 3); }) : spanText(span);
  var y = Number(span.from.slice(0, 4));
  return y + '–' + String(y + 1).slice(2) + ', ' + monthName(span.from.slice(0, 7), true) + ' to ' + monthName(span.to.slice(0, 7), true);
}
function periodBar(span){
  var kind = S.an.kind, back = step(kind, span, -1), on = step(kind, span, 1);
  function label(k){ return KINDS.filter(function(x){ return x[0] === k; })[0][1]; }
  var choose;
  if(phone()){
    choose = h('button.fchip.on', {'data-f':'kind-' + kind, 'aria-haspopup':'dialog', 'aria-label':'Period: ' + label(kind) + '. Change', onclick:function(e){
      openChoices(e.currentTarget, 'Period', KINDS.map(function(k){ return {label:k[1], on:kind === k[0], run:function(){ chooseKind(k[0]); }}; }));
    }}, h('span', {text:label(kind)}), icon('down'));
  } else {
    choose = h('div.seg.kinds', {role:'radiogroup', 'aria-label':'Period'}, KINDS.map(function(k, i){
      return h('button', {role:'radio', 'aria-checked':String(kind === k[0]), tabindex:kind === k[0] ? '0' : '-1', 'data-f':'kind-' + k[0], text:k[1], onclick:function(){ chooseKind(k[0]); },
        onkeydown:function(e){
          var d = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0; if(!d) return;
          e.preventDefault(); e.stopPropagation(); chooseKind(KINDS[(i + d + KINDS.length) % KINDS.length][0]);
        }});
    }));
  }
  var arrows = h('div.stepper', {role:'group', 'aria-label':'Period shown'},
    h('button.ibtn.boxed', {'aria-label':'Period before', title:'Period before', 'data-f':'an-back', disabled:!back, onclick:function(){ setPeriod(kind, back, 'an-back'); }}, icon('back')),
    h('b', {'aria-live':'polite', text:periodLabel(kind, span)}),
    h('button.ibtn.boxed', {'aria-label':'Period after', title:'Period after', 'data-f':'an-on', disabled:!on, onclick:function(){ setPeriod(kind, on, 'an-on'); }}, icon('chevron')));
  function day(key, name){
    return h('label.dfield', null, h('span', {text:name}), h('input.field.date', {type:'date', value:span[key], min:firstStatement(), max:TODAY, 'data-f':'an-' + key,
      onchange:function(e){
        var v = e.target.value; if(!v) return;
        var next = {from:span.from, to:span.to}; next[key] = v;
        if(next.from > next.to) next[key === 'from' ? 'to' : 'from'] = v;
        setPeriod('custom', next, 'an-' + key);
      }}));
  }
  return h('div.period', null, choose, arrows, kind === 'custom' ? h('div.fromto', null, day('from', 'From'), day('to', 'To')) : null);
}

/* ---------- columns, one a month ---------- */
/* o: items {m, parts:[{v, color}], line, note, noteCls, part, none, said, tip, run, key}, name */
var chartSeq = 0;
function monthColumns(box, o){
  var k = Math.max(1, parseFloat(getComputedStyle(box).fontSize) / (phone() ? 16.5 : 15));
  var n = o.items.length, least = Math.round((phone() ? 52 : 44) * k), W = Math.max(box.clientWidth, n * least), H = o.h;
  var slot = W / n, bw = Math.round(Math.min(48, slot * .56)), top = 8, base = H - 40, id = 'ht' + (++chartSeq);
  var hi = 1, lo = 0;
  o.items.forEach(function(it){
    var total = (it.parts || []).reduce(function(a, p){ return a + p.v; }, 0);
    hi = Math.max(hi, total, it.line || 0); lo = Math.min(lo, total);
  });
  var scale = (base - top) / (hi - lo), zero = base + lo * scale;
  var svg = sv('svg', {viewBox:'0 0 ' + W + ' ' + H, width:W, height:H, class:'chart months', role:'group', 'aria-label':o.name});
  svg.appendChild(sv('defs', null, sv('pattern', {id:id, width:7, height:7, patternUnits:'userSpaceOnUse', patternTransform:'rotate(45)'}, sv('rect', {width:3, height:7, class:'hatch'}))));
  svg.appendChild(sv('line', {x1:0, x2:W, y1:Math.round(zero) + .5, y2:Math.round(zero) + .5, class:'grid'}));
  o.items.forEach(function(it, i){
    var x = Math.round(slot * i + (slot - bw) / 2), cx = slot * i + slot / 2;
    var g = sv('g', {class:'col', tabindex:it.run ? '0' : null, role:it.run ? 'button' : 'img', 'data-f':it.key, 'aria-label':it.said});
    g.appendChild(sv('rect', {x:slot * i + 1, y:0, width:slot - 2, height:H, rx:8, class:'hit-area'}));
    var y = zero, shown = (it.parts || []).filter(function(p){ return p.v !== 0; });
    shown.forEach(function(p, k){
      var hh = Math.max(3, Math.abs(p.v) * scale);
      if(p.v > 0){
        var gap = k ? 2 : 0;
        g.appendChild(sv('path', {d:topRound(x, y - hh, bw, Math.max(1, hh - gap), k === shown.length - 1 ? 5 : 0), style:'fill:' + p.color}));
        y -= hh;
      } else g.appendChild(sv('rect', {x:x, y:zero + 1, width:bw, height:hh, style:'fill:' + p.color}));
    });
    if(it.part && shown.length) g.appendChild(sv('path', {d:topRound(x, y, bw, Math.max(0, zero - y), 5), fill:'url(#' + id + ')'}));
    if(it.line != null && !it.none){
      var ly = zero - it.line * scale;
      g.appendChild(sv('line', {x1:x - 5, x2:x + bw + 5, y1:ly, y2:ly, class:'inline-under'}));
      g.appendChild(sv('line', {x1:x - 5, x2:x + bw + 5, y1:ly, y2:ly, class:'inline'}));
    }
    g.appendChild(sv('text', {x:cx, y:base + 18, 'text-anchor':'middle', class:'mlabel', text:monthName(it.m, true) + (it.part ? '*' : '')}));
    g.appendChild(sv('text', {x:cx, y:base + 35, 'text-anchor':'middle', class:'mfig ' + (it.noteCls || ''), text:it.note}));
    if(it.run) press(g, it.run);
    hover(g, g, it.tip);
    svg.appendChild(g);
  });
  add(box, svg);
  box.scrollLeft = box.scrollWidth;
}
function colsBox(name, make){
  var box = h('div.mcols', {'aria-label':name});
  box.redraw = function(){ clear(box); monthColumns(box, make(box)); };
  later.push(function(){ if(box.clientWidth) box.redraw(); });
  return box;
}
function tipRows(tip, rows){
  rows.forEach(function(r){
    var row = h('div.trow2', null, r[2] ? h('i' + (r[2] === 'line' ? '.ln' : '')) : h('i.nokey'), h('span', {text:r[0]}), h('b', {text:r[1]}));
    if(r[2] && r[2] !== 'line') row.style.setProperty('--c', r[2]);
    add(tip, row);
  });
}

/* ---------- 1. in, out and left over ---------- */
function signed(v){ return (v > 0 ? '+' : '') + short(v); }
function flowSection(span){
  var list = monthsOf(span), t = flow(rowsIn(span.from, span.to));
  function line(cls, name, value, color){
    var key = h('i' + (color === 'line' ? '.ln' : color ? '' : '.nokey'), {'aria-hidden':'true'});
    if(color && color !== 'line') key.style.setProperty('--c', color);
    return h('div.lrow' + (cls ? '.' + cls : ''), null, key, h('dt', {text:name}), h('dd', {text:value}));
  }
  var gone = list.filter(function(f){ return f.state === 'none'; });
  var partly = list.filter(function(f){ return f.state === 'partly'; });
  var notes = [];
  if(gone.length) notes.push((gone.length > 1 ? monthName(gone[0].month) + ' to ' + monthName(gone[gone.length - 1].month) : monthFull(gone[0].month)) + ': no statements.');
  if(partly.length) notes.push('* ' + names(partly.map(function(f){ return monthName(f.month); })) + ': partly in.');
  if(t.left < 0) notes.push('More went out than came in.');
  var ledger = h('dl.ledger', {'aria-label':'The whole period'},
    line('', 'Money in', money(t.moneyIn), 'line'),
    line('', 'Spent', money(-t.spent), 'var(--fl-spent)'),
    line('', 'Loans', money(-t.beside), 'var(--fl-loans)'),
    line('sum', 'Left over', money(t.left)),
    line('of', 'Set aside', money(t.aside), 'var(--fl-aside)'),
    line('of', 'Stayed in the bank', money(t.stayed), 'var(--fl-stayed)'));
  var chart = colsBox('Each month', function(box){
    return {name:'Money in, and where it went, each month', h:Math.max(phone() ? 220 : 252, box.clientHeight), items:list.map(function(f){
      var none = f.state === 'none';
      return {m:f.month, key:'flow-' + f.month, none:none, part:f.state === 'partly', line:f.moneyIn,
        parts:none ? [] : [{v:Math.max(0, f.spent), color:'var(--fl-spent)'}, {v:Math.max(0, f.beside), color:'var(--fl-loans)'}, {v:Math.max(0, f.aside), color:'var(--fl-aside)'}, {v:Math.max(0, f.stayed), color:'var(--fl-stayed)'}],
        note:none ? '·' : signed(f.left), noteCls:f.left < 0 ? 'neg' : '',
        said:monthFull(f.month) + (none ? ', no statements' : ', in ' + money(f.moneyIn) + ', spent ' + money(f.spent) + ', loans ' + money(f.beside) + ', left over ' + money(f.left) + (f.state === 'partly' ? ', partly in' : '')),
        run:none ? null : function(){ S.month = S.tmonth = f.month; S.bday = null; goTab('overview'); focusKey('tab-overview'); },
        tip:function(tip){
          add(tip, [h('div.tsub', {text:monthFull(f.month) + (f.state === 'partly' ? ', partly in' : '')}), h('b', {text:none ? 'No statements' : money(f.left) + ' left over'})]);
          if(!none) tipRows(tip, [['Money in', money(f.moneyIn), 'line'], ['Spent', money(f.spent), 'var(--fl-spent)'], ['Loans', money(f.beside), 'var(--fl-loans)'], ['Set aside', money(f.aside), 'var(--fl-aside)'], ['Stayed', money(f.stayed), 'var(--fl-stayed)']]);
        }};
    })};
  });
  return h('section.apart.flow', {'aria-labelledby':'h-flow'},
    h('header.ph', null, h('h2', {id:'h-flow', text:'In, out and left over'}), h('span.sub', {text:'Under each month, what was left over'})),
    h('div.flowgrid', null, h('div.ledgerbox', null, ledger, notes.map(function(x){ return h('p.sub', {text:x}); })), chart));
}

/* ---------- 2. net balance over time ---------- */
function balanceSection(span){
  var id = S.anAcct, all = units(), u = all.filter(function(x){ return x.id === id; })[0];
  var points = pointsOf(span, id), known = points.filter(function(p){ return p.amount != null; });
  var what = u ? u.name + (u.kind === 'bank' ? '' : ', owed') : 'Net balance';
  var pick = h('button.fchip', {'data-f':'an-acct', 'aria-haspopup':'dialog', 'aria-label':'Balance of ' + what + '. Change', onclick:function(e){
    var rows = [{label:'Net balance', on:!id, run:function(){ S.anAcct = ''; render(); focusKey('an-acct'); }}].concat(all.map(function(x){
      return {label:x.name + (x.kind === 'loan' || x.kind === 'card' ? ', owed' : ''), on:x.id === id, run:function(){ S.anAcct = x.id; render(); focusKey('an-acct'); }};
    }));
    openChoices(e.currentTarget, 'Balance of', rows);
  }}, h('span', {text:u ? u.name : 'Net balance'}), icon('down'));
  var head = [];
  if(known.length){
    var last = known[known.length - 1], first = known[0], d = last.amount - first.amount;
    var more = Math.abs(d) < 100 ? 'About the same as' : money(Math.abs(d)) + (d > 0 ? ' more than' : ' less than');
    head.push(h('p.figure', {text:money(last.amount)}), h('p.why', {text:'On ' + dayText(last.day) + (last.incomplete ? ', from the last known amounts' : '') + '.' +
      (known.length > 1 ? ' ' + more + ' on ' + dayText(first.day) + '.' : '')}));
  } else head.push(h('p.why', {text:'Nothing is known in this period.'}));
  var chart = colsBox('Balance at the end of each month', function(){
    return {name:what + ' at the end of each month. Press a month to open Balances', h:phone() ? 190 : 210, items:points.map(function(p){
      var none = p.amount == null;
      return {m:p.month, key:'pt-' + p.month, part:p.incomplete, none:none, parts:none ? [] : [{v:p.amount, color:u && u.kind !== 'bank' ? 'var(--fl-loans)' : 'var(--fl-stayed)'}],
        note:none ? '·' : short(p.amount),
        said:monthFull(p.month) + (none ? ', not known' : ', ' + money(p.amount) + (p.incomplete ? ', incomplete' : '') + '. Open Balances on ' + dayText(p.day)),
        run:none ? null : function(){ openBalances(p.day); },
        tip:function(tip){ add(tip, [h('div.tsub', {text:dayText(p.day) + (p.incomplete ? ', incomplete' : '')}), h('b', {text:none ? 'Not known' : money(p.amount)})]); }};
    })};
  });
  var keys = h('p.keyline', null, h('span', null, h('i.solid' + (u && u.kind !== 'bank' ? '.stone' : ''), {'aria-hidden':'true'}), 'All in'),
    points.some(function(p){ return p.incomplete; }) ? h('span', null, h('i.hatched', {'aria-hidden':'true'}), 'Incomplete (*)') : null,
    h('span.sub', {text:'Press a month for its balances'}));
  return h('section.apart.overtime', {'aria-labelledby':'h-bal'},
    h('header.ph', null, h('h2', {id:'h-bal', text:'Balance over time'}), pick),
    head, chart, keys);
}

/* ---------- 3 and 4. categories and payees ---------- */
function categorySection(span){
  var prior = spanBefore(span), now = flow(rowsIn(span.from, span.to)), then = prior && flow(rowsIn(prior.from, prior.to));
  var rows = rowsIn(span.from, span.to);
  var cats = Object.keys(now.by).concat(prior ? Object.keys(then.by).filter(function(c){ return !(c in now.by); }) : [])
    .map(function(c){ return {name:c, amt:now.by[c] || 0, change:prior ? (now.by[c] || 0) - (then.by[c] || 0) : null, n:rows.filter(function(t){ return hasCategory(t) && catOf(t) === c; }).length}; })
    .sort(function(a, b){ return b.amt - a.amt; });
  var max = Math.max.apply(null, cats.map(function(c){ return c.amt; }).concat([1]));
  var n = monthsOf(span).length;
  return h('section.apart.cats' + (prior ? '' : '.alone'), {'aria-labelledby':'h-cat'},
    h('header.ph', null, h('h2', {id:'h-cat', text:'Categories'}), h('span.sub', {text:prior ? 'Against ' + spanText(prior) : 'Nothing to compare with'})),
    prior ? null : h('p.sub.nocompare', {text:'Statements do not cover all of ' + (n > 1 ? 'these ' + n + ' months and the ' + n + ' before' : 'this and the one before') + ', in whole months.'}),
    cats.map(function(r){
      var diff = r.change == null ? '' : Math.abs(r.change) < 500 ? 'about the same' : money(Math.abs(r.change)) + (r.change > 0 ? ' more' : ' less');
      var b = h('button.cat', {'data-f':'acat-' + slug(r.name), 'aria-label':r.name + ', ' + money(r.amt) + (diff ? ', ' + diff : '') + ', ' + plural(r.n, 'payment') + '. Show payments', onclick:function(){ showTx({cat:r.name, month:'', from:span.from, to:span.to}); }},
        h('span.fill', {'aria-hidden':'true', style:'width:' + Math.max(0, r.amt / max * 100) + '%'}),
        catTile(r.name), h('span.cn', null, h('b', {text:r.name})),
        h('span.ca', {text:money(r.amt)}), h('span.cd', {text:diff}));
      return tint(b, r.name);
    }),
    cats.length ? h('div.total', null, h('span', {text:'Spent'}), h('b', {text:money(now.spent)}), h('span.cd', {text:prior ? (now.spent >= then.spent ? money(now.spent - then.spent) + ' more' : money(then.spent - now.spent) + ' less') : ''})) : h('p.sub', {text:'Nothing was spent.'}));
}
function payeeSection(span){
  var list = paidMost(rowsIn(span.from, span.to));
  return h('section.apart.payees', {'aria-labelledby':'h-pay'},
    h('header.ph', null, h('h2', {id:'h-pay', text:'Paid the most'})),
    list.map(function(x){
      return h('button.prow', {'data-f':'apay-' + x.id, 'aria-label':x.name + ', ' + money(x.amt) + ', ' + plural(x.n, 'payment') + '. Show payments', onclick:function(){ showTx({payee:x.id, month:'', from:span.from, to:span.to}); }},
        face(x.id, 's'), h('span.grow', null, h('b', {text:x.name}), h('small', {text:plural(x.n, 'payment')})), h('span.amt', {text:money(x.amt)}));
    }),
    list.length ? null : h('p.sub', {text:'Nothing was spent.'}));
}

function analysis(col){
  var span = anSpan();
  add(col, h('div.an', null, periodBar(span),
    h('div.surface.sheet', null, flowSection(span), balanceSection(span), h('div.pair', null, categorySection(span), payeeSection(span))),
    everySection()));
}
function everySection(){
  var box = h('section.every', {id:'every', 'aria-labelledby':'h-every'},
    h('header.ph', null, h('h2', {id:'h-every', text:'Every month'}), h('span.sub', {text:'The last twelve months, whatever period is chosen above'})));
  monthly(box);
  return box;
}
