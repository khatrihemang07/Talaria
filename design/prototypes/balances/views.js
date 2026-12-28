'use strict';
/* The four places: Overview, Transactions, Balances, Analysis. */
var TABS = [['overview','Overview'],['tx','Transactions'],['balances','Balances'],['analysis','Analysis']];
var guard = 0;          /* presses on the card are ignored for a moment after it moves on */
var later = [];         /* charts, drawn once their boxes have a width */

function goTab(tab){ closeAll(); S.tab = tab; S.renaming = false; S.checked = {}; render(); $('scroll').scrollTop = 0; onScroll(); }
function pickMonth(m){ S.month = m; S.tmonth = m; S.from = S.to = ''; S.bday = null; S.sel = null; S.limit = 150; render(); }
function showTx(f){
  S.fcat = f.cat || ''; S.fdir = f.dir || ''; S.facct = f.acct || ''; S.q = f.q || ''; S.tmonth = f.month == null ? S.month : f.month; S.sel = f.sel || null; S.limit = 150;
  S.from = f.from || ''; S.to = f.to || ''; S.fpayee = f.payee || ''; if(S.from || S.to) S.tmonth = '';
  goTab('tx');
  if(f.sel){
    if(phone()) openDetailSheet(f.sel);
    else { var r = document.querySelector('[data-f="row-' + f.sel + '"]'); if(r){ r.scrollIntoView({block:'center'}); r.focus({preventScroll:true}); } }
  } else focusKey('tab-tx');
}
function openSearch(){ if(!DB.tx.length) return; if(S.tab !== 'tx') goTab('tx'); var q = $('q'); if(q) q.focus(); }
function clearSearch(){ S.q = ''; S.sel = null; render(); if($('q')) $('q').focus(); }

/* ---------- header ---------- */
function header(){
  if(S.place !== 'money') return h('div.head', null, h('h1', {text:PLACES[S.place]}));
  var seg = h('div.seg.places', {role:'tablist', 'aria-label':'Transactions'}, TABS.map(function(t){
    return h('button', {role:'tab', 'aria-selected':String(S.tab === t[0]), tabindex:S.tab === t[0] ? '0' : '-1', text:t[1], 'data-f':'tab-' + t[0], onclick:function(){ goTab(t[0]); },
      onkeydown:function(e){
        var d = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0; if(!d) return;
        e.preventDefault(); e.stopPropagation();
        var next = TABS[(TABS.findIndex(function(x){ return x[0] === t[0]; }) + d + TABS.length) % TABS.length][0];
        goTab(next); focusKey('tab-' + next);
      }});
  }));
  return h('div.head', null, h('h1', {text:'Transactions'}), seg, h('div.tools', null,
    ibtn('Search (/)', 'search', openSearch, {disabled:!DB.tx.length, 'data-f':'search'}),
    ibtn('Categories and statements', 'settings', function(){ openSettings(); }, {'data-f':'gear'})));
}

/* ---------- body ---------- */
function renderBody(){
  var col = clear($('col'));
  later = [];
  var fill = S.place === 'money' && S.tab === 'tx' && DB.tx.length && !phone();
  col.className = fill ? 'fill' : '';
  $('scroll').classList.toggle('noscroll', !!fill);
  if(S.place !== 'money'){
    add(col, h('div.surface.card.blank', null, h('h2', {text:PLACES[S.place] + ' is not part of this prototype'}), h('p', {text:'This design is about Transactions.'}), btn('Go to Transactions', function(){ go('money'); }, '.primary')));
    return;
  }
  if(S.state === 'needs') add(col, stopCards());
  if(S.state === 'first') add(col, arrivingCard());
  if(!DB.tx.length){ if(S.state !== 'first') add(col, emptyCard()); return; }
  if(S.tab === 'overview') overview(col);
  else if(S.tab === 'tx') transactions(col);
  else if(S.tab === 'balances') balances(col);
  else analysis(col);
  later.forEach(function(f){ f(); });
}
function chartBox(cls, draw){
  var box = h('div.' + cls);
  later.push(function(){ var w = box.clientWidth; if(!w) return; add(box, draw(w, box.clientHeight)); box.scrollLeft = box.scrollWidth; });
  return box;
}
function emptyCard(){
  return h('div.surface.card.blank', null, h('span.bigicon', {'aria-hidden':'true'}, icon('file')), h('h2', {text:'No statements yet'}),
    h('p', {text:'Talaria reads your bank and card statements from mail, or from files you add. Your spending shows here as soon as the first one is in.'}),
    h('div.actions', null, btn('Add a statement file', function(){ S.state = 'first'; reset(); }, '.primary'), btn('Choose senders', function(){ openSettings('statements'); })));
}

/* ---------- overview ---------- */
function joinNames(a){ return a.length > 1 ? a[0] + ' and ' + a[1] : a[0]; }
function why(m){
  if(!complete(m)) return coverLine(m).replace('Partly in: ', 'So far, from ') + ' Not compared until the month is in.';
  var u = usual(m); if(!u) return 'A usual month shows after three months of statements.';
  var d = monthStats(m).spent - u.spent;
  if(Math.abs(d) < 100) return 'About the same as a usual month.';
  var moved = catRows(m).map(function(r){ return {name:r.name, d:(r.amt - r.usual) * (d > 0 ? 1 : -1)}; }).filter(function(r){ return r.d > 0; }).sort(function(a, b){ return b.d - a.d; });
  var names = moved.slice(0, moved.length > 1 && moved[0].d < Math.abs(d) * .7 ? 2 : 1).map(function(r){ return r.name; });
  return money(Math.abs(d)) + (d > 0 ? ' more' : ' less') + ' than usual' + (names.length ? ', mostly ' + joinNames(names) : '') + '.';
}
function overview(col){
  var m = S.month, s = monthStats(m);
  var legend = stackOrder().filter(function(c){ return months().some(function(x){ return (monthStats(x).by[c] || 0) > 0; }); });
  var main = h('section.surface.card.maincard', {'aria-label':'Spent in ' + monthName(m)},
    h('div.figrow', null, h('div', null, h('h2.eyebrow', {text:'Spent in ' + monthName(m) + (complete(m) ? '' : ', partly in')}), h('p.figure', {text:money(s.spent)})),
      btn('See payments', function(){ showTx({month:m}); }, '.plain.go')),
    h('p.why', {text:why(m)}),
    chartBox('chartbox', function(w, hh){ return stackedChart(Math.max(w, phone() ? CHART.length * 46 : 0), hh, pickMonth); }),
    h('div.keys2', null, legend.map(function(c){ return tint(h('button.key', {'data-f':'key-' + slug(c), onclick:function(){ showTx({cat:c}); }}, h('i'), h('span', {text:c})), c); })));
  var row1 = h('div.row1', null, main, sideCard());
  var rows = catRows(m).filter(function(r){ return r.amt !== 0 || r.usual; });
  var max = Math.max.apply(null, rows.map(function(r){ return r.amt; }).concat([1]));
  var where = h('section.surface.card.where', null,
    h('header.ch', null, h('h2', {text:'Where it went'}), h('span.sub', {text:complete(m) && usual(m) ? 'Compared with a usual month' : monthFull(m)})),
    rows.map(function(r){
      var n = s.list.filter(function(t){ return catOf(t) === r.name; }).length;
      var diff = complete(m) && r.usual != null ? against(r.amt, r.usual) : '';
      var b = h('button.cat', {'data-f':'cat-' + slug(r.name), onclick:function(){ showTx({cat:r.name}); }},
        h('span.fill', {'aria-hidden':'true', style:'width:' + Math.max(0, r.amt / max * 100) + '%'}),
        catTile(r.name), h('span.cn', null, h('b', {text:r.name}), h('small', {text:plural(n, 'payment')})),
        h('span.ca', {text:money(r.amt)}), h('span.cd', {text:diff}));
      return tint(b, r.name);
    }),
    h('div.total', null, h('span', {text:'Spent'}), h('b', {text:money(s.spent)}), h('span.cd')));
  var right = h('div.stackcol', null,
    tileCard('Money in', s.moneyIn, 'var(--money-in)', function(x){ return monthStats(x).moneyIn; }, {dir:'in'}, 'inn'),
    netTile(m),
    sideNames().map(function(c){ return tileCard(c, s.side[c] || 0, catLook(c).color, function(x){ return monthStats(x).side[c] || 0; }, {cat:c}, catLook(c).icon); }),
    monthlyCard(m));
  add(col, [row1, h('div.row2', null, where, right)]);
}
function tileCard(label, value, color, of, filter, ic){
  var el = h('section.surface.card.tile3');
  el.style.setProperty('--c', color);
  add(el, [h('button.tl', {'data-f':'tile-' + slug(label), 'aria-label':label + ', ' + money(value) + '. Show payments', onclick:function(){ showTx(filter); }},
      h('span.ctile', {'aria-hidden':'true'}, icon(ic)), h('span', null, h('small', {text:label}), h('b' + (filter.dir ? '.in' : ''), {text:(filter.dir && value ? '+' : '') + money(value)}))),
    chartBox('mini', function(w){ return miniColumns({w:w, h:46, bar:12, months:CHART, values:CHART.map(of), on:S.month, color:color, key:'mini-' + slug(label), name:label + ' by month', run:pickMonth}); })]);
  return el;
}
/* net balance at the end of the month shown; pressing it opens Balances */
function netTile(m){
  var day = minDay(monthEnd(m), TODAY), s = snapshot(day);
  var points = CHART.map(function(x){ return snapshot(minDay(monthEnd(x), TODAY)); });
  var partly = function(x){ var p = points[CHART.indexOf(x)]; return p.behind.length + p.unknown.length > 0; };
  var bad = s.behind.length + s.unknown.length > 0;
  var label = 'Net balance, ' + dayMid(day) + (bad ? ', incomplete' : '');
  var el = h('section.surface.card.tile3.nettile');
  el.style.setProperty('--c', 'var(--accent)');
  add(el, [h('button.tl', {'data-f':'tile-net', 'aria-label':label + ', ' + (s.net == null ? 'not known' : money(s.net)) + '. Open Balances', onclick:function(){ openBalances(day); }},
      h('span.ctile', {'aria-hidden':'true'}, icon('bank')), h('span', null, h('small', {text:label}), h('b', {text:s.net == null ? 'Not known' : money(s.net)}))),
    chartBox('mini', function(w){ return miniColumns({w:w, h:46, bar:12, months:CHART, values:points.map(function(p){ return p.net || 0; }), on:m, color:'var(--accent)', key:'mini-net', name:'Net balance at the end of each month', part:partly, partWord:'incomplete', run:pickMonth}); })]);
  return el;
}
function monthlyCard(m){
  var list = monthlyRows(), seen = list.filter(function(x){ return x.by[m]; }).length;
  return h('section.surface.card.soon', null,
    h('header.ch', null, h('h2', {text:'Every month'}), h('button.link', {text:'All ' + list.length, 'data-f':'all-monthly', onclick:function(){ goEvery(); }})),
    h('p.sub.note', {text:seen + ' of ' + list.length + ' seen in ' + monthName(m)}),
    list.slice().sort(function(a, b){ return b.amt - a.amt; }).slice(0, 5).map(function(x){
      var ok = !!x.by[m];
      return h('button.mini-row', {'data-f':'soon-' + x.id, onclick:function(){ goEvery(x.id); }},
        face(x.id, 's'), h('span.grow.cut', {text:DB.payees[x.id].name}), h('span.amt', {text:money(x.amt)}),
        h('span.tick' + (ok ? '.ok' : ''), {role:'img', 'aria-label':ok ? 'Seen in ' + monthName(m) : 'Not seen in ' + monthName(m), title:ok ? 'Seen in ' + monthName(m) : 'Not seen in ' + monthName(m)}, ok ? icon('check') : null));
    }));
}

/* the right third: who is this, else the largest payments */
var WHO_CHIPS = ['Friends and others','Family','Home and bills','Eating out','Groceries','Travel and transport'];
function sideCard(){
  var list = whoList();
  if(!list.length){
    var top = inMonth(S.month).filter(function(t){ return t.dir === 'out'; }).sort(function(a, b){ return b.amt - a.amt; }).slice(0, 6);
    return h('section.surface.card.sidecard', null, h('header.ch', null, h('h2', {text:'Largest in ' + monthName(S.month)})),
      top.map(function(t){
        return h('button.mini-row.tall', {'data-f':'big-' + t.id, onclick:function(){ showTx({sel:t.id}); }},
          txFace(t), h('span.grow', null, h('b.cut', {text:title(t)}), h('small.cut', {text:dayShort(t.date) + ' · ' + catOf(t)})), h('span.amt', {text:money(t.amt)}));
      }));
  }
  var x = list[0], p = DB.payees[x.id];
  return h('section.surface.card.sidecard.whocard', {'aria-label':'Who is this?'},
    h('header.ch', null, h('h2', {text:'Who is this?'}), list.length > 1 ? h('button.link', {text:(list.length - 1) + ' more', 'data-f':'who-more', onclick:openWho}) : null),
    h('div.whobody', null, h('div.whoinfo', null, h('div.whohead', null, face(x.id, 'l'), h('b', {text:p.name}), h('span.sub', {text:money(x.amt) + ' in ' + plural(x.n, 'payment')})),
    h('div.pays', null, outTo(x.id).slice(0, 3).map(function(t){ return h('div.pay', null, h('span', {text:dayShort(t.date)}), h('span.sub', {text:account(t.acct).name}), h('b', {text:money(t.amt)})); }))),
    whoChips(p, 'card')));
}
function whoChips(p, where){
  function place(cat){
    if(Date.now() - guard < 400) return;
    guard = Date.now();
    var undo = placePayee(p, cat);
    done(undo, p.name + ' is now in ' + cat);
    if(where === 'card') focusKey('chip-' + slug(cat));
  }
  var names = WHO_CHIPS.filter(catInfo);
  allCats().forEach(function(c){ if(!LOOK[c] && counts(c)) names.push(c); });
  return h('div.whochips', {role:'group', 'aria-label':'Place ' + p.name + ' in'}, names.map(function(c){
      return tint(h('button.cchip', {'data-f':'chip-' + slug(c), 'data-acts':true, onclick:function(){ place(c); }}, icon(catLook(c).icon), h('span', {text:c})), c);
    }),
    h('button.cchip.else', {'data-f':'chip-else', onclick:function(e){ openPicker(e.currentTarget, {title:'Where does ' + p.name + ' go?', choose:place}); }}, icon('dots'), h('span', {text:'Something else'})));
}

/* ---------- transactions ---------- */
function filtered(){
  var list = S.q ? searchList(S.q) : sorted();
  return list.filter(function(t){
    if(!S.q && S.tmonth && monthOf(t) !== S.tmonth) return false;
    if(!S.q && (S.from && t.date < S.from || S.to && t.date > S.to)) return false;
    if(S.fcat && catOf(t) !== S.fcat) return false;
    if(S.fpayee && t.payee !== S.fpayee) return false;
    if(S.facct && !S.facct.split('+').some(function(a){ return t.acct === a || t.to === a || t.loan === a; })) return false;
    if(S.fdir === 'in' && !(t.dir === 'in' && !t.refund)) return false;
    if(S.fdir === 'out' && t.dir !== 'out') return false;
    return true;
  });
}
function filterChip(key, label, on, ic, options, clearIt){
  var b = h('button.fchip' + (on ? '.on' : ''), {'data-f':'f-' + key, 'aria-haspopup':'dialog', onclick:function(e){ openChoices(e.currentTarget, options.title, options.rows()); }},
    ic, h('span', {text:label}), icon('down'));
  return h('span.fwrap' + (on && clearIt ? '.clearable' : ''), null, b,
    on && clearIt ? h('button.fx', {'aria-label':'Remove filter ' + label, 'data-f':'fx-' + key, onclick:function(){ clearIt(); S.sel = null; render(); focusKey('f-' + key); }}, icon('close')) : null);
}
function setFilter(k, v){ S[k] = v; if(k === 'tmonth'){ S.from = S.to = ''; if(v) S.month = v; } S.sel = null; S.limit = 150; render(); }
function datesText(){
  if(S.from && S.to) return dayMid(S.from) + ' to ' + dayMid(S.to);
  return S.from ? 'From ' + dayMid(S.from) : 'Up to ' + dayMid(S.to);
}
/* the Month filter: two days, else one of the months */
function monthChip(){
  var dated = !S.q && !!(S.from || S.to), on = !S.q && (dated || !!S.tmonth);
  var label = S.q ? 'All months' : dated ? datesText() : S.tmonth ? monthName(S.tmonth) : 'All months';
  var b = h('button.fchip' + (on ? '.on' : ''), {'data-f':'f-month', 'aria-haspopup':'dialog', disabled:!!S.q, onclick:function(e){ openMonths(e.currentTarget); }}, icon('calendar'), h('span', {text:label}), icon('down'));
  return h('span.fwrap' + (dated ? '.clearable' : ''), null, b, dated ? h('button.fx', {'aria-label':'Remove dates ' + label, 'data-f':'fx-month', onclick:function(){ setFilter('tmonth', S.month); focusKey('f-month'); }}, icon('close')) : null);
}
function openMonths(anchor){
  var l = popover(anchor, 'Month', function(l){
    var from = h('input.field', {type:'date', value:S.from, max:TODAY, 'data-f':'d-from', 'aria-label':'From'});
    var to = h('input.field', {type:'date', value:S.to, max:TODAY, 'data-f':'d-to', 'aria-label':'To'});
    var err = h('p.err', {role:'alert'});
    function show(){
      var a = from.value, b = to.value;
      if(!a && !b){ err.textContent = 'Choose a From or a To date.'; from.focus(); return; }
      if(a && b && a > b){ err.textContent = 'From is after To.'; to.setAttribute('aria-invalid', 'true'); to.focus(); return; }
      closeLayer(l); S.from = a; S.to = b; S.tmonth = ''; S.sel = null; S.limit = 150; render(); focusKey('f-month');
    }
    function row(label, on, m){
      return h('button.nav', {'aria-pressed':String(on), 'data-f':'o-' + (m || 'all'), onclick:function(){ closeLayer(l); setFilter('tmonth', m); focusKey('f-month'); }}, h('span.lbl', {text:label}), on ? icon('check') : null);
    }
    var none = !S.from && !S.to;
    return [h('h2', {text:'Month'}),
      h('div.range', null, h('label', null, h('span.label', {text:'From'}), from), h('label', null, h('span.label', {text:'To'}), to), h('button.btn.primary', {text:'Show', 'data-main':true, 'data-f':'d-show', onclick:show})), err,
      h('div.choices', null, row('All months', none && !S.tmonth, ''), months().slice().reverse().map(function(m){ return row(monthFull(m) + (m === '2026-12' ? ', partly in' : ''), none && S.tmonth === m, m); }))];
  });
  var on = l.node.querySelector('[aria-pressed="true"]') || l.node.querySelector('input'); on.focus({preventScroll:true});
  l.node.scrollTop = 0;
}
/* whose closing balance the day headings show: one account, its own bill, and no rows hidden */
function dayAccount(){
  if(!S.facct || S.q || S.fcat || S.fdir || S.fpayee) return null;
  var u = unitOf(S.facct);
  return u && !u.shared ? u : null;
}
function filterBar(){
  var u = S.facct && unitOf(S.facct);
  return h('div.filters', null,
    monthChip(),
    filterChip('cat', S.fcat || 'Category', !!S.fcat, S.fcat ? catTile(S.fcat, 'xs') : icon('dots'), {title:'Category', rows:function(){
      return [{label:'All categories', on:!S.fcat, run:function(){ setFilter('fcat', ''); }}].concat(allCats().concat(['Not sorted']).map(function(c){
        return {label:c, cat:c, on:S.fcat === c, run:function(){ setFilter('fcat', c); }}; })); }}, function(){ S.fcat = ''; }),
    filterChip('acct', S.facct ? (S.facct.indexOf('+') >= 0 ? u.name : account(S.facct).name) : 'Account', !!S.facct, icon('card'), {title:'Account', rows:function(){
      return [{label:'All accounts', on:!S.facct, run:function(){ setFilter('facct', ''); }}].concat(DB.accounts.map(function(a){
        return {label:a.name + ' · ' + a.last, on:S.facct === a.id, run:function(){ setFilter('facct', a.id); }}; })); }}, function(){ S.facct = ''; }),
    filterChip('dir', S.fdir === 'in' ? 'Money in' : S.fdir === 'out' ? 'Money out' : 'In and out', !!S.fdir, icon('swap'), {title:'In and out', rows:function(){
      return [['', 'In and out'], ['out', 'Money out'], ['in', 'Money in']].map(function(o){ return {label:o[1], on:S.fdir === o[0], run:function(){ setFilter('fdir', o[0]); }}; }); }}, function(){ S.fdir = ''; }),
    S.fpayee ? h('span.fwrap.clearable', null, h('span.fchip.on', null, icon('people'), h('span', {text:DB.payees[S.fpayee].name})),
      h('button.fx', {'aria-label':'Remove filter ' + DB.payees[S.fpayee].name, onclick:function(){ S.fpayee = ''; S.sel = null; render(); }}, icon('close'))) : null);
}
function transactions(col){
  var input = h('input.field', {id:'q', type:'search', 'data-f':'q', placeholder:phone() ? 'Search' : 'Search payees, notes and printed text', 'aria-label':'Search all transactions', value:S.q, autocomplete:'off',
    oninput:function(e){ S.q = e.target.value; S.sel = null; S.limit = 150; drawList(); },
    onkeydown:function(e){ if(e.key === 'ArrowDown' || e.key === 'Enter'){ e.preventDefault(); var r = col.querySelector('.hit[tabindex="0"]'); if(r) r.focus(); } }});
  var listBody = h('div.lscroll', {'data-keep':'list'});
  var pane = h('section.surface.listpane', {'aria-label':'Transactions'},
    h('div.ltop', null, h('div.search', null, icon('search'), input,
      S.q ? h('button.fx', {'aria-label':'Clear search', 'data-f':'q-x', onclick:clearSearch}, icon('close')) : null), h('div.fbar')),
    listBody, h('div.selhold'));
  var detail = h('section.surface.detailpane', {'aria-label':'Selected payment', 'data-keep':'detail'});
  add(col, h('div.split', null, pane, phone() ? null : detail));
  drawList();
}
function drawList(){
  var pane = document.querySelector('.listpane'); if(!pane) return;
  var list = filtered(), body = clear(pane.querySelector('.lscroll'));
  add(clear(pane.querySelector('.fbar')), filterBar());
  Object.keys(S.checked).forEach(function(id){ if(!list.some(function(t){ return t.id === id; })) delete S.checked[id]; });
  if(!S.sel || !list.some(function(t){ return t.id === S.sel; })) S.sel = list.length ? (list.filter(function(t){ return t.dir === 'out'; })[0] || list[0]).id : null;
  var out = list.filter(function(t){ return t.dir === 'out'; }), inn = list.filter(function(t){ return t.dir === 'in'; });
  var shared = S.facct && !S.q && unitOf(S.facct).shared, one = dayAccount();
  add(body, h('p.count', {'aria-live':'polite', text:plural(list.length, 'payment') + (out.length ? ' · ' + money(sum(out)) + ' out' : '') + (inn.length ? ' · ' + money(sum(inn)) + ' in' : '') +
    (shared ? ' · no daily balance, as two cards share this bill' : '')}));
  if(!list.length) add(body, h('div.none', null, h('b', {text:'Nothing matches'}), h('p.sub', {text:S.q ? 'Try a shorter word, a payee or an amount.' : 'Try another month or remove a filter.'}),
    btn('Show everything', function(){ S.q = ''; S.fcat = S.facct = S.fdir = S.tmonth = S.from = S.to = S.fpayee = ''; render(); })));
  byDay(list.slice(0, S.limit)).forEach(function(d){
    var all = list.filter(function(t){ return t.date === d.date; });
    var o = sum(all.filter(function(t){ return t.dir === 'out'; })), i = sum(all.filter(function(t){ return t.dir === 'in'; }));
    var date = dayName(d.date) + (S.tmonth && !S.q ? '' : ' ' + d.date.slice(0, 4));
    if(one){
      var label = one.kind === 'bank' ? 'Balance' : 'Owed';
      add(body, h('h3.day.withbal', null, h('span.dleft', null, h('span', {text:date}), o ? h('small', {text:money(o) + ' out'}) : i ? h('small.in', {text:'+' + money(i) + ' in'}) : null),
        h('span.dbal', null, h('small', {text:label}), h('b', {text:money(standing(one.id, d.date))}))));
    } else add(body, h('h3.day', null, h('span', {text:date}), o ? h('span', {text:money(o)}) : i ? h('span.in', {text:'+' + money(i)}) : h('span')));
    d.list.forEach(function(t){ add(body, txRow(t)); });
  });
  if(list.length > S.limit) add(body, h('div.more', null, btn('Show ' + Math.min(150, list.length - S.limit) + ' more', function(){ S.limit += 150; drawList(); })));
  drawDetail(); drawSelbar();
}
function txRow(t){
  var on = t.id === S.sel;
  var box = h('input', {type:'checkbox', 'aria-label':'Select ' + title(t) + ', ' + money(t.amt), 'data-f':'chk-' + t.id, tabindex:on ? '0' : '-1', checked:!!S.checked[t.id], onchange:function(e){ toggleCheck(t.id, e.target.checked); }});
  var row = h('div.trow' + (on ? '.on' : '') + (S.checked[t.id] ? '.picked' : ''), {'data-id':t.id, onclick:function(e){ if(!e.target.closest('button, input, label')) choose(t.id, true); }},
    h('label.chk', null, box),
    h('button.hit', {'data-f':'row-' + t.id, tabindex:on ? '0' : '-1', 'aria-current':on ? 'true' : null, onclick:function(){ choose(t.id, true); }},
      txFace(t), h('span.who', null, h('b.cut', {text:title(t)}), h('small.cut', {text:(t.dir === 'transfer' ? 'From ' : '') + account(t.acct).name + (isRefund(t) ? ' · refund' : '') + (t.note ? ' · ' + t.note : '')}))),
    h('span.pillcell', null, pill(t, function(e){ choose(t.id); pickFor(t, e.currentTarget); })),
    amountEl(t));
  return row;
}
/* a row becomes the selected one without redrawing the list */
function choose(id, openOnPhone){
  S.sel = id; S.renaming = false; S.allEarlier = false;
  by('.trow').forEach(function(r){
    var on = r.getAttribute('data-id') === id; r.classList.toggle('on', on);
    var b = r.querySelector('.hit'); b.tabIndex = on ? 0 : -1; on ? b.setAttribute('aria-current', 'true') : b.removeAttribute('aria-current');
    r.querySelector('input').tabIndex = on ? 0 : -1;
  });
  if(phone()){ if(openOnPhone) openDetailSheet(id); }
  else { drawDetail(); var d = document.querySelector('.detailpane'); if(d) d.scrollTop = 0; }
}
function toggleCheck(id, on){
  if(on) S.checked[id] = true; else delete S.checked[id];
  var r = document.querySelector('.trow[data-id="' + id + '"]'); if(r){ r.classList.toggle('picked', on); r.querySelector('input').checked = on; }
  drawSelbar();
}
function drawSelbar(){
  var pane = document.querySelector('.listpane'); if(!pane) return;
  var hold = clear(pane.querySelector('.selhold'));
  var ids = Object.keys(S.checked), list = ids.map(txById).filter(Boolean);
  pane.classList.toggle('picking', !!list.length);
  if(!list.length){ placeToasts(); return; }
  var out = sum(list.filter(function(t){ return t.dir === 'out'; })), inn = sum(list.filter(function(t){ return t.dir === 'in'; }));
  var can = list.filter(function(t){ return t.dir !== 'transfer' && !(t.dir === 'in' && !t.refund); });
  add(hold, h('div.selbar', {role:'toolbar', 'aria-label':'Selected payments'},
    h('span.n', null, h('b', {text:list.length + ' selected'}), h('small', {text:[out ? money(out) + ' out' : '', inn ? money(inn) + ' in' : ''].filter(Boolean).join(' · ')})),
    h('button.btn.primary', {'data-f':'sel-cat', disabled:!can.length, onclick:function(e){
      openPicker(e.currentTarget, {title:'Category for ' + plural(can.length, 'payment'), choose:function(cat){
        var was = can.map(function(t){ return setCategory(t, cat, false); });
        S.checked = {};
        done(function(){ was.forEach(function(u){ u(); }); }, plural(can.length, 'payment') + ' moved to ' + cat);
      }});
    }}, 'Category'),
    h('button.btn', {text:'Clear', 'data-f':'sel-clear', onclick:function(){ S.checked = {}; drawList(); focusKey('row-' + S.sel); }})));
  placeToasts();
}
function pageEscape(){
  if(S.place !== 'money') return false;
  if(Object.keys(S.checked).length){ S.checked = {}; drawList(); focusKey('row-' + S.sel); return true; }
  var a = document.activeElement;
  if(S.tab === 'tx' && a && a.closest('.detailpane')){ focusKey('row-' + S.sel); return true; }
  if(S.tab === 'analysis' && a && a.closest('.detailpane')){ focusKey('m-' + S.psel); return true; }
  if(S.q){ clearSearch(); return true; }
  return false;
}
function pageKey(e){
  if(S.place !== 'money') return;
  var t = document.activeElement, down = e.key === 'ArrowDown' || e.key === 'j', up = e.key === 'ArrowUp' || e.key === 'k';
  var inList = t && t.closest && t.closest(S.tab === 'tx' ? '.lscroll' : '.mlist');
  if(S.tab === 'overview' || S.tab === 'balances' || (!down && !up && e.key !== 'Enter' && e.key !== 'x')) return;
  if(!inList && (t !== document.body || S.tab !== 'tx')) return;
  var rows = by(S.tab === 'tx' ? '.trow .hit' : '.mrow2');
  var i = rows.indexOf(t.closest ? t.closest(S.tab === 'tx' ? '.hit' : '.mrow2') : null);
  if(i < 0) i = rows.findIndex(function(r){ return r.getAttribute('aria-current') === 'true'; });
  if(down || up){
    e.preventDefault();
    var n = rows[Math.max(0, Math.min(rows.length - 1, i < 0 ? 0 : i + (down ? 1 : -1)))]; if(!n) return;
    n.focus({preventScroll:true}); n.scrollIntoView({block:'nearest'});
    if(S.tab === 'tx') choose(n.getAttribute('data-f').slice(4)); else choosePayee(n.getAttribute('data-f').slice(2));
  } else if(e.key === 'x' && S.tab === 'tx' && i >= 0){
    e.preventDefault(); var id = rows[i].getAttribute('data-f').slice(4); toggleCheck(id, !S.checked[id]);
  } else if(e.key === 'Enter' && i >= 0 && !phone()){
    e.preventDefault();
    if(S.tab === 'tx') choose(rows[i].getAttribute('data-f').slice(4)); else choosePayee(rows[i].getAttribute('data-f').slice(2));
    var first = document.querySelector('.detailpane button'); if(first) first.focus();
  }
}

/* ---------- the detail of a payment ---------- */
function drawDetail(){
  var d = document.querySelector('.detailpane'); if(!d || S.tab !== 'tx') return;
  clear(d);
  var t = S.sel && txById(S.sel);
  if(!t){ add(d, h('p.sub.nodetail', {text:'No payment selected.'})); return; }
  add(d, detailParts(t, function(){ drawDetail(); }));
}
function nameBlock(pid, redraw){
  var p = DB.payees[pid];
  if(S.renaming){
    var field = h('input.field', {value:p.name, 'data-f':'rename', 'aria-label':'Payee name', maxlength:40});
    field.defaultValue = p.name;
    var save = function(){
      if(!S.renaming) return;
      var v = field.value.trim(), was = p.name; S.renaming = false;
      if(v && v !== was){ p.name = v; done(function(){ p.name = was; }, 'Renamed to ' + v); } else redraw();
    };
    field.addEventListener('keydown', function(e){ if(e.key === 'Enter'){ e.preventDefault(); e.stopPropagation(); save(); focusKey('rename-btn'); } });
    field.addEventListener('blur', function(){ afterPress(save); });
    setTimeout(function(){ if(field.isConnected){ field.focus(); field.select(); } }, 0);
    return h('div.pname', null, field);
  }
  return h('div.pname', null, h('h2', {text:p.name}), ibtn('Rename payee', 'pencil', function(){ S.renaming = true; redraw(); }, {'data-f':'rename-btn'}));
}
function payeeMonths(pid, dir){
  return CHART.map(function(m){ return sum(payments(pid).filter(function(t){ return monthOf(t) === m && t.dir === dir; })); });
}
function detailParts(t, redraw){
  var a = account(t.acct);
  var head = h('header.dhead', null, txFace(t, 'l'),
    t.payee ? nameBlock(t.payee, redraw) : h('div.pname', null, h('h2', {text:title(t)})),
    h('p.dfig' + (t.dir === 'in' ? '.in' : ''), {text:amountText(t)}),
    t.dir !== 'transfer' && !(t.dir === 'in' && !t.refund) ? tint(h('button.pill.big', {'data-f':'dpill-' + t.id, 'aria-label':'Category: ' + catOf(t) + '. Change', onclick:function(e){ pickFor(t, e.currentTarget); }},
      icon(catLook(catOf(t)).icon), h('span.pn', {text:catOf(t)}), icon('down')), catOf(t)) : pill(t));
  var facts = h('dl.facts', null,
    h('div', null, h('dt', {text:'Date'}), h('dd', {text:dayName(t.date) + ' ' + t.date.slice(0, 4)})),
    h('div', null, h('dt', {text:t.dir === 'transfer' ? 'From' : 'Account'}), h('dd', {text:a.name + ' · ' + a.last})),
    t.dir === 'transfer' ? h('div', null, h('dt', {text:'To'}), h('dd', {text:account(t.to).name + ' · ' + account(t.to).last})) : null,
    /* only what the bank printed: banks and loans print a balance on each row, cards do not */
    a.kind === 'Savings' ? h('div', null, h('dt', {text:'Balance after'}), h('dd', {text:money(standing(a.id, t.date, t))})) : null,
    t.loan ? h('div', null, h('dt', {text:'Owed after, ' + account(t.loan).name}), h('dd', {text:money(standing(t.loan, t.date, t))})) : null);
  var note = h('textarea.field', {rows:2, 'aria-label':'Note', placeholder:'Add a note', 'data-f':'note'}); note.value = t.note;
  note.addEventListener('blur', function(){
    var v = note.value.trim(); if(v === t.note) return;
    var was = t.note; t.note = v; afterPress(function(){ done(function(){ t.note = was; }, v ? 'Note saved' : 'Note removed'); });
  });
  var printed = h('details.printed', null, h('summary', {'data-f':'printed'}, h('span', {text:'What the bank printed'}), icon('down')), t.printed.map(function(x){ return h('code', {text:x}); }));
  var out = [head, facts, note, printed];
  if(t.dir === 'transfer'){
    out.push(h('div.why2', null, h('p.sub', {text:'Money moving between your own accounts. It counts nowhere.'}),
      btn('This was not a transfer', function(){ var u = notTransfer(t); done(u, 'Now counted as a payment'); })));
    return out;
  }
  var pid = t.payee, dir = t.dir === 'in' && !t.refund ? 'in' : 'out', vals = payeeMonths(pid, dir);
  var color = dir === 'in' ? 'var(--money-in)' : catLook(catOf(t)).color;
  var earlier = payments(pid).filter(function(x){ return x.id !== t.id; });
  var box = h('div.hist');
  var drawIt = function(){ var w = box.clientWidth; if(w) add(clear(box), miniColumns({w:w, h:96, bar:26, labels:true, months:CHART, values:vals, on:monthOf(t), color:color, key:'hist', name:DB.payees[pid].name + ' by month', values_top:4,
    run:function(m){ var f = payments(pid).filter(function(x){ return monthOf(x) === m; })[0]; if(f) showPayment(f.id); }})); };
  if(box) setTimeout(drawIt, 0);
  out.push(h('section.dsec', null, h('header.ch', null, h('h2', {text:'Past months'}), h('span.sub', {text:money(sum(payments(pid).filter(function(x){ return x.dir === dir; }))) + ' in all'})), box));
  if(earlier.length) out.push(h('section.dsec', null, h('header.ch', null, h('h2', {text:'Other payments'})),
    earlier.slice(0, 5).map(function(x){
      return h('button.mini-row', {'data-f':'earlier-' + x.id, onclick:function(){ showPayment(x.id); }}, h('span.d', {text:dayShort(x.date)}), h('span.grow.cut.sub', {text:account(x.acct).name}), amountEl(x));
    }),
    earlier.length > 5 ? h('button.link.all', {text:'Show all ' + (earlier.length + 1), 'data-f':'show-all', onclick:function(){ closeAll(); showTx({q:DB.payees[pid].name, month:''}); }}) : null));
  else out.push(h('p.sub', {text:'This is the only payment with them.'}));
  return out;
}
/* from the detail, go to another payment */
function showPayment(id){
  var t = txById(id);
  var sheet = stack.filter(function(l){ return l.tx; })[0];
  if(sheet){ sheet.tx = id; S.renaming = false; sheet.draw(sheet); return; }
  if(S.tab === 'tx' && filtered().some(function(x){ return x.id === id; })){
    if(filtered().findIndex(function(x){ return x.id === id; }) >= S.limit){ S.limit = filtered().length; drawList(); }
    choose(id); var r = document.querySelector('[data-f="row-' + id + '"]'); if(r){ r.scrollIntoView({block:'center'}); r.focus({preventScroll:true}); }
  } else { S.month = monthOf(t); showTx({month:monthOf(t), sel:id}); }
}

/* ---------- every month ---------- */
function monthlyRows(){
  return Object.keys(MONTHLY).map(function(id){
    var p = DB.payees[id], byM = {}, days = [];
    outTo(id).forEach(function(t){ var m = monthOf(t); if(!byM[m] || t.amt > byM[m].amt) byM[m] = t; });
    var full = MONTHS.filter(function(m){ return byM[m] && complete(m); });
    var vals = full.map(function(m){ days.push(Number(byM[m].date.slice(8))); return byM[m].amt; });
    days.sort(function(a, b){ return a - b; });
    var last = vals[vals.length - 1], i = vals.length - 1;
    while(i >= 0 && vals[i] === last) i--;
    var run = vals.length - 1 - i, note = '', amt = last, about = false;
    if(i >= 1 && run >= 2 && vals[i - 1] === vals[i]) note = money(Math.abs(last - vals[i])) + (last > vals[i] ? ' more' : ' less') + ' since ' + monthName(full[i + 1], true);
    else if(vals.some(function(v){ return v !== last; })){ var s = vals.slice().sort(function(a, b){ return a - b; }); amt = s[Math.floor(s.length / 2)]; note = 'Amount varies'; about = true; }
    return {id:id, by:byM, amt:amt, about:about, note:note, day:days[Math.floor(days.length / 2)] || 1, p:p};
  }).sort(function(a, b){ return b.amt - a.amt; });
}
function ordinal(n){ return n + (n % 10 === 1 && n !== 11 ? 'st' : n % 10 === 2 && n !== 12 ? 'nd' : n % 10 === 3 && n !== 13 ? 'rd' : 'th'); }
var GROUPS = ['Loans and investments','Home and bills','People','Other'];
function groupOf(x){
  if(!counts(x.p.cat)) return GROUPS[0];
  if(x.p.cat === 'Home and bills') return GROUPS[1];
  return x.p.kind === 'person' ? GROUPS[2] : GROUPS[3];
}
function dots(x){
  return h('span.dots', {role:'img', 'aria-label':'Seen in ' + plural(CHART.filter(function(m){ return x.by[m]; }).length, 'month') + ' of 12'}, CHART.map(function(m){
    return h('i' + (x.by[m] ? '.on' : '') + (m === '2026-12' ? '.part' : ''), {title:monthName(m) + (x.by[m] ? ', ' + money(x.by[m].amt) : ', not seen') + (m === '2026-12' ? ' (partly in)' : '')});
  }));
}
function monthly(col){
  var list = monthlyRows();
  if(!list.length){ add(col, h('div.surface.card.blank', null, h('h2', {text:'Nothing repeats yet'}), h('p', {text:'A payment shows here once it has come in three of the last four complete months.'}))); return; }
  if(!list.some(function(x){ return x.id === S.psel; })) S.psel = list.filter(function(x){ return groupOf(x) === GROUPS[0]; }).concat(list)[0].id;
  var m = S.month, total = sum(list), seen = list.filter(function(x){ return x.by[m]; }).length;
  var body = h('div.lscroll.mlist', {'data-keep':'monthly'},
    GROUPS.map(function(g){
      var rows = list.filter(function(x){ return groupOf(x) === g; });
      if(!rows.length) return null;
      return [h('h3.day.grp', null, h('span', {text:g}), h('span', {text:money(sum(rows)) + ' a month'})), rows.map(function(x){
        var on = x.id === S.psel;
        var b = h('button.mrow2' + (on ? '.on' : ''), {'data-f':'m-' + x.id, 'aria-current':on ? 'true' : null, tabindex:on ? '0' : '-1', onclick:function(){ choosePayee(x.id, true); }},
          face(x.id), h('span.who', null, h('b.cut', {text:x.p.name}), h('small.cut', {text:'Around the ' + ordinal(x.day)})), dots(x),
          h('span.ma', null, h('b', {text:money(x.amt)}), x.note ? h('small', {text:x.note}) : null));
        return tint(b, x.p.cat);
      })];
    }));
  var pane = h('section.surface.listpane', {'aria-label':'What repeats'},
    h('div.ltop.sumrow', null, h('div', null, h('h3.eyebrow', {text:'Goes out every month'}), h('p.figure.small', {text:'About ' + money(total)})),
      h('p.sub', {text:seen + ' of ' + list.length + ' seen in ' + monthName(m)})),
    h('div.mhead', {'aria-hidden':'true'}, h('span.dots', null, CHART.map(function(x){ return h('i' + (x === m ? '.cur' : ''), {text:monthName(x, true).charAt(0)}); })), h('span.ma')),
    body);
  add(col, h('div.split', null, pane, phone() ? null : h('section.surface.detailpane', {'aria-label':'Selected payee', 'data-keep':'payee'})));
  later.push(drawPayee);
}
function choosePayee(id, openOnPhone){
  S.psel = id; S.renaming = false;
  by('.mrow2').forEach(function(r){
    var on = r.getAttribute('data-f') === 'm-' + id; r.classList.toggle('on', on); r.tabIndex = on ? 0 : -1;
    on ? r.setAttribute('aria-current', 'true') : r.removeAttribute('aria-current');
  });
  if(phone()){ if(openOnPhone) openPayeeSheet(id); }
  else { drawPayee(); var d = document.querySelector('.detailpane'); if(d) d.scrollTop = 0; }
}
function drawPayee(){
  var d = document.querySelector('.detailpane'); if(!d || S.tab !== 'analysis') return;
  add(clear(d), payeeParts(S.psel, drawPayee));
}
function payeeParts(pid, redraw){
  var x = monthlyRows().filter(function(r){ return r.id === pid; })[0];
  var p = DB.payees[pid], vals = payeeMonths(pid, 'out'), list = outTo(pid);
  if(!list.length) return [];
  var box = h('div.hist');
  setTimeout(function(){ var w = box.clientWidth; if(w) add(clear(box), miniColumns({w:w, h:150, bar:30, labels:true, months:CHART, values:vals, on:S.month, color:catLook(p.cat).color, key:'hist', name:p.name + ' by month', values_top:4,
    run:function(m){ var f = list.filter(function(t){ return monthOf(t) === m; })[0]; if(f){ closeAll(); S.month = m; showTx({month:m, sel:f.id}); } }})); }, 0);
  return [h('header.dhead', null, face(pid, 'l'), nameBlock(pid, redraw),
      h('p.dfig', {text:x ? money(x.amt) : money(sum(list))}),
      h('p.sub', {text:x ? (x.about ? 'A usual month, ' : 'Every month, ') + 'around the ' + ordinal(x.day) + (x.note && !x.about ? ' · ' + x.note : '') : plural(list.length, 'payment')}),
      payeePill(pid, function(e){ openPicker(e.currentTarget, {title:'All payments to ' + p.name, current:p.cat, choose:function(c){
        done(setCategory(list[0], c, true), p.name + ' is now in ' + c); focusKey('ppill-' + pid); }}); })),
    h('section.dsec', null, h('header.ch', null, h('h2', {text:'Month by month'}), h('span.sub', {text:money(sum(list)) + ' in all'})), box),
    h('section.dsec', null, h('header.ch', null, h('h2', {text:'Payments'})), list.slice(0, 10).map(function(t){
      return h('button.mini-row', {'data-f':'mp-' + t.id, onclick:function(){ closeAll(); S.month = monthOf(t); showTx({month:monthOf(t), sel:t.id}); }},
        h('span.d', {text:dayShort(t.date)}), h('span.grow.cut.sub', {text:account(t.acct).name}), amountEl(t));
    }))];
}
