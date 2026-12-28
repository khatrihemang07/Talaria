'use strict';
/* What was held and owed on a day, and what a span of days adds up to. All worked from the same
   rows the list shows, so every place agrees: net = held - owed, left over = in - spent - loans
   = set aside + stayed. The shapes follow MoneyBalances and MoneyAnalysis in the app. */

var OLD_DAYS = 60;

function iso(d){ return d.getFullYear() + '-' + String(d.getMonth() + 1).padStart(2, '0') + '-' + String(d.getDate()).padStart(2, '0'); }
function dateOf(s){ return new Date(s + 'T12:00:00'); }
function daysFrom(a, b){ return Math.round((dateOf(b) - dateOf(a)) / 86400000); }
function monthEnd(m){ return m + '-' + String(lastDay(m)).padStart(2, '0'); }
function addMonths(m, n){ var d = new Date(Number(m.slice(0, 4)), Number(m.slice(5)) - 1 + n, 1); return iso(d).slice(0, 7); }
function minDay(a, b){ return a < b ? a : b; }
function dayText(d){ return Number(d.slice(8)) + ' ' + monthName(d.slice(0, 7)) + (d.slice(0, 4) === TODAY.slice(0, 4) ? '' : ' ' + d.slice(0, 4)); }
function dayMid(d){ return Number(d.slice(8)) + ' ' + monthName(d.slice(0, 7), true) + (d.slice(0, 4) === TODAY.slice(0, 4) ? '' : ' ' + d.slice(0, 4)); }

/* what one account shows as: a card bill is one unit however many cards it lists */
function units(){
  var all = DB.accounts.filter(function(a){ return a.first; });
  var list = [];
  all.forEach(function(a){
    if(a.id === 'nr') return;
    if(a.id === 'na') list.push({id:'na+nr', ids:['na','nr'], name:'Northway Card', names:[account('na').name, account('nr').name], kind:'card', shared:true});
    else list.push({id:a.id, ids:[a.id], name:a.name, names:[a.name], kind:a.kind === 'Savings' ? 'bank' : a.kind === 'Loan' ? 'loan' : 'card'});
  });
  return list;
}
function unitOf(id){ return units().filter(function(u){ return u.id === id || u.ids.indexOf(id) >= 0; })[0]; }

/* how one row changes what an account held, or what was owed on it */
function change(t, id){
  var a = account(id);
  if(a.kind === 'Loan') return t.loan === id ? -t.principal : 0;
  if(a.kind === 'Credit card'){
    if(t.to === id) return -t.amt;
    return t.acct !== id ? 0 : t.dir === 'out' ? t.amt : -t.amt;
  }
  if(t.to === id) return t.amt;
  return t.acct !== id ? 0 : t.dir === 'in' ? t.amt : -t.amt;
}
function rowOrder(a, b){ return a.date < b.date ? -1 : a.date > b.date ? 1 : Number(a.id.slice(1)) - Number(b.id.slice(1)); }
/* what one account stood at after every row up to a day, or up to and with a given row */
function standing(id, day, row){
  var a = account(id), sum = a.open;
  DB.tx.forEach(function(t){
    if(row ? rowOrder(t, row) <= 0 : t.date <= day) sum += change(t, id);
  });
  return sum;
}
function newestStatement(){ return DB.accounts.reduce(function(x, a){ return a.upto > x ? a.upto : x; }, ''); }
function firstStatement(){ return DB.accounts.reduce(function(x, a){ return a.first && a.first < x ? a.first : x; }, '9999'); }

/* a unit on a day: null where nothing is known of it */
function balanceOf(u, day){
  var a = account(u.ids[0]);
  if(day < a.first) return null;
  var known = minDay(day, a.upto);
  var amount = u.ids.reduce(function(x, id){ return x + standing(id, known); }, 0);
  var bill = a.billDay || lastDay(known.slice(0, 7));
  return {unit:u, amount:amount, owed:u.kind !== 'bank', asOf:known < day ? known : null, known:known,
    workedOut:u.kind === 'card' && Number(known.slice(8)) !== bill,
    old:u.kind !== 'loan' && daysFrom(a.upto, minDay(day, newestStatement())) > OLD_DAYS};
}
function snapshot(day){
  var s = {day:day, bank:[], cards:[], loans:[], old:[], held:0, owed:0, behind:[], unknown:[], net:null};
  units().forEach(function(u){
    var b = balanceOf(u, day);
    if(!b){ if(u.kind !== 'loan' && account(u.ids[0]).open) s.unknown.push(u.name); return; }
    if(b.old){ s.old.push(b); return; }
    if(u.kind === 'loan'){ s.loans.push(b); return; }
    (u.kind === 'bank' ? s.bank : s.cards).push(b);
    if(u.kind === 'bank') s.held += b.amount; else s.owed += b.amount;
    if(b.asOf) s.behind.push(u.name);
  });
  if(s.bank.length || s.cards.length) s.net = s.held - s.owed;
  else s.unknown = [];
  return s;
}
/* the month ends the arrows step through, never past today */
function dayBefore(day){
  var end = monthEnd(addMonths(day.slice(0, 7), -1));
  return end >= monthEnd(firstStatement().slice(0, 7)) ? end : null;
}
function dayAfter(day){
  if(day >= TODAY) return null;
  var m = day.slice(0, 7), end = day < monthEnd(m) ? monthEnd(m) : monthEnd(addMonths(m, 1));
  return end < firstStatement() ? monthEnd(firstStatement().slice(0, 7)) : minDay(end, TODAY);
}

/* ---------- a span of days ---------- */
function rowsIn(from, to){ return DB.tx.filter(function(t){ return t.date >= from && t.date <= to; }); }
function flow(rows){
  var f = {moneyIn:0, spent:0, beside:0, aside:0, by:Object.create(null)};
  rows.forEach(function(t){
    if(t.dir === 'in' && !t.refund){ f.moneyIn += t.amt; return; }
    if(!hasCategory(t)) return;
    var c = catOf(t), v = t.dir === 'out' ? t.amt : -t.amt;
    if(counts(c)){ f.spent += v; f.by[c] = (f.by[c] || 0) + v; }
    else if(c === 'Investments') f.aside += v;
    else f.beside += v;
  });
  f.left = f.moneyIn - f.spent - f.beside;
  f.stayed = f.left - f.aside;
  return f;
}
/* the months of a span, the first and last perhaps part of one */
function monthsOf(span){
  var out = [];
  for(var m = span.from.slice(0, 7); m <= span.to.slice(0, 7); m = addMonths(m, 1)){
    var from = m + '-01' < span.from ? span.from : m + '-01', to = minDay(monthEnd(m), span.to);
    var f = flow(rowsIn(from, to)), any = !!DB.cover[m] && Object.keys(DB.cover[m]).length > 0;
    f.month = m;
    f.state = !any ? 'none' : complete(m) && from === m + '-01' && to === monthEnd(m) ? 'open' : 'partly';
    out.push(f);
  }
  return out;
}
function lastOpen(){ return MONTHS.filter(complete).slice(-1)[0]; }

/* a period: n months, a financial year (April to March) or any two days */
var KINDS = [['3','3 months'], ['6','6 months'], ['12','12 months'], ['fy','Financial year'], ['custom','Custom']];
function spanFor(kind, end){
  if(kind === 'fy'){
    var y = Number(end.slice(0, 4)) - (Number(end.slice(5)) < 4 ? 1 : 0);
    return {from:y + '-04-01', to:minDay(monthEnd((y + 1) + '-03'), monthEnd(lastOpen()))};
  }
  return {from:addMonths(end, 1 - Number(kind)) + '-01', to:monthEnd(end)};
}
function step(kind, span, by){
  if(kind === 'fy'){
    var y = Number(span.from.slice(0, 4)) + by;
    var next = {from:y + '-04-01', to:minDay(monthEnd((y + 1) + '-03'), monthEnd(lastOpen()))};
    return next.from > next.to || next.to < firstStatement() ? null : next;
  }
  var n = monthsOf(span).length;
  var s = {from:addMonths(span.from.slice(0, 7), by * n) + '-01', to:monthEnd(addMonths(span.to.slice(0, 7), by * n))};
  if(kind === 'custom'){ if(s.from > TODAY || s.to < firstStatement()) return null; s.to = minDay(s.to, TODAY); return s; }
  return s.to < firstStatement() || s.to > monthEnd(lastOpen()) ? null : s;
}
/* the same length of time just before, where statements cover both */
function spanBefore(span){
  var list = monthsOf(span), n = list.length;
  var prior = {from:addMonths(span.from.slice(0, 7), -n) + '-01', to:monthEnd(addMonths(span.to.slice(0, 7), -n))};
  if(span.from.slice(8) !== '01' || span.to !== monthEnd(span.to.slice(0, 7))) return null;
  var both = list.concat(monthsOf(prior));
  return both.every(function(f){ return f.state === 'open'; }) ? prior : null;
}
/* "June to November 2026", "December 2025 to May 2026", "3 to 18 December 2026" */
function spanText(span){
  var a = span.from, b = span.to, am = a.slice(0, 7), bm = b.slice(0, 7), whole = a.slice(8) === '01' && b === monthEnd(bm);
  if(!whole) return Number(a.slice(8)) + ' ' + monthName(am, true) + (a.slice(0, 4) === b.slice(0, 4) ? '' : ' ' + a.slice(0, 4)) + ' to ' + Number(b.slice(8)) + ' ' + monthName(bm, true) + ' ' + b.slice(0, 4);
  if(am === bm) return monthFull(am);
  return monthName(am) + (a.slice(0, 4) === b.slice(0, 4) ? '' : ' ' + a.slice(0, 4)) + ' to ' + monthFull(bm);
}
/* net balance, or one account, at the end of each month of a span */
function pointsOf(span, id){
  return monthsOf(span).map(function(f){
    var day = minDay(minDay(monthEnd(f.month), span.to), TODAY);
    if(!id){
      var s = snapshot(day);
      return {month:f.month, day:day, amount:s.net, incomplete:s.behind.length + s.unknown.length > 0};
    }
    var b = balanceOf(units().filter(function(u){ return u.id === id; })[0], day);
    return {month:f.month, day:day, amount:b ? b.amount : null, incomplete:!!(b && b.asOf)};
  });
}
function paidMost(rows){
  return byPayee(rows.filter(function(t){ return hasCategory(t) && counts(catOf(t)); })).slice(0, 10);
}
/* ₹43k, ₹1.3L: for under a column */
function short(n){
  var a = Math.abs(n), s = n < 0 ? '−' : '';
  if(a >= 10000000) return s + '₹' + (a / 10000000).toFixed(1).replace(/\.0$/, '') + 'Cr';
  if(a >= 100000) return s + '₹' + (a / 100000).toFixed(a >= 1000000 ? 1 : 2).replace(/\.?0+$/, '') + 'L';
  if(a >= 1000) return s + '₹' + Math.round(a / 1000) + 'k';
  return s + '₹' + Math.round(a);
}
function names(list){ return list.length < 2 ? list.join('') : list.slice(0, -1).join(', ') + ' and ' + list[list.length - 1]; }
