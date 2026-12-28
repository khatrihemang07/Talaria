'use strict';
/* Balances: what was held and owed on one day. A figure, a sentence and lists; no charts. */

function balanceDay(){ return S.bday || minDay(monthEnd(S.month), TODAY); }
function goDay(day, focus){
  S.bday = day; render(); $('scroll').scrollTop = 0; onScroll();
  if(focus) focusKey(focus) || focusKey('day');
}
function openBalances(day){ S.bday = day; goTab('balances'); focusKey('tab-balances'); }

function endings(u){ return u.ids.map(function(id){ return '·· ' + account(id).last; }).join(' and '); }
function amountOf(b){ return b.owed && b.amount < 0 ? money(-b.amount) + ' in credit' : money(b.amount); }

function balanceRow(b, run){
  var u = b.unit, ic = u.kind === 'bank' ? 'bank' : u.kind === 'card' ? 'card' : 'rising';
  if(u.kind === 'loan') ic = 'house';
  var title = u.shared ? names(u.names) : u.name;
  var notes = [endings(u) + (u.shared ? ', one bill' : '')];
  if(!b.asOf && b.workedOut) notes.push('worked out from payments');
  var el = h('button.brow', {'data-f':'bal-' + u.id, 'aria-label':title + ', ' + amountOf(b) + (b.owed ? ' owed' : '') + (b.asOf ? ', last known ' + dayText(b.asOf) : b.workedOut ? ', worked out from payments' : '') + '. Show payments',
      onclick:run || function(){ showTx({acct:u.id, month:'', to:balanceDay()}); }},
    h('span.btile' + (u.kind === 'bank' ? '' : '.stone'), {'aria-hidden':'true'}, icon(ic)),
    h('span.who', null, h('b', {text:title}), h('small', {text:notes.join(' · ')}),
      b.asOf ? h('small.late', {text:'Last known ' + dayText(b.asOf)}) : null),
    h('span.bamt', {text:amountOf(b)}), h('span.bchev', {'aria-hidden':'true'}, icon('chevron')));
  return el;
}
function balanceGroup(title, total, list){
  if(!list.length) return null;
  return h('section.bgroup', {'aria-label':title},
    h('div.ghead', null, h('h2', {text:title}), total ? h('span', {text:total}) : null),
    h('div.surface.brows', null, list.map(function(b){ return balanceRow(b); })));
}
function openOlder(list){
  openLayer('modal older', 'Older accounts', function(l){
    frame(l, {id:'older', name:'Older accounts', body:[
      h('p.sub', {text:'Their statements stopped more than 60 days before this day, so they are not in net.'}),
      h('div.brows.flat', null, list.map(function(b){ return balanceRow(b, function(){ closeAll(); showTx({acct:b.unit.id, month:'', to:balanceDay()}); }); }))],
      foot:btn('Done', function(){ closeLayer(l); }, '.primary', {'data-main':true})});
  });
}

function sentence(s){
  if(s.net == null) return ['No statement goes back this far.'];
  var out = ['Held ' + money(s.held) + (s.owed > 0 ? ', less ' + money(s.owed) + ' owed on cards.' : s.owed < 0 ? ', and ' + money(-s.owed) + ' in credit on cards.' : '. Nothing was owed on cards.')];
  return out;
}

function balances(col){
  var day = balanceDay(), s = snapshot(day), back = dayBefore(day), on = dayAfter(day);
  var field = h('input.field.date', {type:'date', value:day, max:TODAY, min:'2025-01-01', 'aria-label':'Day', 'data-f':'day',
    onchange:function(e){ var v = e.target.value; if(v && v <= TODAY && v >= '2025-01-01') goDay(v, 'day'); }});
  var when = h('div.when', {role:'group', 'aria-label':'Day shown'},
    h('button.ibtn.boxed', {'aria-label':'Month end before', title:'Month end before', 'data-f':'day-back', disabled:!back, onclick:function(){ goDay(back, 'day-back'); }}, icon('back')),
    field,
    h('button.ibtn.boxed', {'aria-label':'Month end after', title:'Month end after', 'data-f':'day-on', disabled:!on, onclick:function(){ goDay(on, 'day-on'); }}, icon('chevron')),
    h('button.btn.today', {text:'Today', 'data-f':'day-today', 'aria-pressed':String(day === TODAY), onclick:function(){ goDay(TODAY, 'day-today'); }}));

  var label = s.net == null ? 'Net balance' : s.behind.length ? 'Net balance, last known' : s.unknown.length ? 'Net balance, incomplete' : 'Net balance';
  var left = h('section.net', {'aria-label':'Net balance on ' + dayText(day)}, when,
    h('h2.netlabel', {text:label + ' on ' + dayText(day)}),
    h('p.netfig' + (s.net == null ? '.unknown' : ''), {text:s.net == null ? 'Not known' : money(s.net)}),
    sentence(s).map(function(x){ return h('p.netsay', {text:x}); }),
    s.behind.length ? h('p.netwarn', null, icon('warn'), h('span', {text:'Behind: ' + names(s.behind) + '. Each shows its last known amount and date.'})) : null,
    s.unknown.length ? h('p.netwarn', null, icon('warn'), h('span', {text:'Not counted: ' + names(s.unknown) + ', with no statement this far back.'})) : null);

  var loanOwed = s.loans.reduce(function(a, b){ return a + b.amount; }, 0);
  var right = h('div.groups', null,
    balanceGroup('Bank accounts', money(s.held), s.bank),
    balanceGroup('Cards', s.owed < 0 ? money(-s.owed) + ' in credit' : money(s.owed) + ' owed', s.cards),
    balanceGroup('Loans, not in net', money(loanOwed) + ' owed', s.loans),
    s.old.length ? h('button.surface.olderrow', {'data-f':'older', 'aria-haspopup':'dialog', onclick:function(){ openOlder(s.old); }},
      h('span.grow', {text:'Older accounts, not in net'}), h('span.n', {text:String(s.old.length)}), h('span.bchev', {'aria-hidden':'true'}, icon('chevron'))) : null);
  add(col, h('div.bal', null, left, right));
}
