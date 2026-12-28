'use strict';
/* Everything shown is worked out here from the transactions, so the figures always agree. */
var DB, MONTHLY = {};

var MN = ['January','February','March','April','May','June','July','August','September','October','November','December'];
var DN = ['Sunday','Monday','Tuesday','Wednesday','Thursday','Friday','Saturday'];
function money(n){ return (n < 0 ? '−' : '') + '₹' + Math.abs(Math.round(n)).toLocaleString('en-IN'); }
function monthName(m, short){ var s = MN[Number(m.slice(5)) - 1]; return short ? s.slice(0, 3) : s; }
function monthFull(m){ return monthName(m) + ' ' + m.slice(0, 4); }
function monthOf(t){ return t.date.slice(0, 7); }
function dayName(d){ var x = new Date(d + 'T12:00:00'); return DN[x.getDay()] + ' ' + x.getDate() + ' ' + MN[x.getMonth()]; }
function dayShort(d){ return Number(d.slice(8)) + ' ' + monthName(d.slice(0, 7), true); }
function plural(n, one, many){ return n + ' ' + (n === 1 ? one : many || one + 's'); }
function sum(list){ return list.reduce(function(a, t){ return a + t.amt; }, 0); }

function account(id){ return DB.accounts.filter(function(a){ return a.id === id; })[0]; }
function txById(id){ return DB.tx.filter(function(t){ return t.id === id; })[0]; }
function payeeOf(t){ return t.payee ? DB.payees[t.payee] : null; }
function isRefund(t){ return t.dir === 'in' && t.refund; }
function hasCategory(t){ return t.dir === 'out' || isRefund(t); }
function catOf(t){ return hasCategory(t) ? t.cat || payeeOf(t).cat : null; }
function catInfo(name){ return DB.cats.filter(function(c){ return c.name === name; })[0]; }
function counts(name){ var c = catInfo(name); return c ? c.counts : true; }
function allCats(){ return DB.cats.map(function(c){ return c.name; }); }
function title(t){
  if(t.dir === 'transfer') return t.bill ? account(t.to).name + ' bill' : 'To ' + account(t.to).name;
  return payeeOf(t).name;
}
function subLine(t){
  if(t.dir === 'transfer') return 'Transfer from ' + account(t.acct).name + ', not counted';
  if(isRefund(t)) return 'Refund, ' + catOf(t) + ' · ' + account(t.acct).name;
  return (t.dir === 'in' ? 'Money in' : catOf(t)) + ' · ' + account(t.acct).name;
}
function amountText(t){ return (t.dir === 'in' ? '+' : '') + money(t.amt); }
function newest(a, b){ return a.date < b.date ? 1 : a.date > b.date ? -1 : Number(b.id.slice(1)) - Number(a.id.slice(1)); }
function sorted(){ return DB.tx.slice().sort(newest); }
function inMonth(m){ return DB.tx.filter(function(t){ return monthOf(t) === m; }).sort(newest); }
function months(){ return MONTHS.filter(function(m){ return DB.tx.some(function(t){ return monthOf(t) === m; }); }); }

/* ---------- a month's figures ---------- */
function monthStats(m){
  var s = {m:m, by:Object.create(null), spent:0, moneyIn:0, side:{}, list:inMonth(m)};
  s.list.forEach(function(t){
    if(t.dir === 'in' && !t.refund) s.moneyIn += t.amt;
    if(!hasCategory(t)) return;
    var c = catOf(t);
    s.by[c] = (s.by[c] || 0) + (t.dir === 'out' ? t.amt : -t.amt);
  });
  Object.keys(s.by).forEach(function(c){ if(counts(c)) s.spent += s.by[c]; else s.side[c] = s.by[c]; });
  return s;
}
function lastDay(m){ return new Date(Number(m.slice(0, 4)), Number(m.slice(5)), 0).getDate(); }
function complete(m){
  var c = DB.cover[m]; if(!c) return false;
  var last = m + '-' + lastDay(m);
  /* the bank accounts whose statements have begun; one that ended long ago holds no month up */
  return DB.accounts.every(function(a){ return a.kind !== 'Savings' || a.first > last || a.upto < '2026-06-01' || c[a.id] >= lastDay(m); });
}
function coverLine(m){
  if(complete(m)) return 'All accounts are in for ' + monthName(m) + '.';
  var c = DB.cover[m] || {};
  var here = DB.accounts.filter(function(a){ return c[a.id]; }).map(function(a){ return a.name + ' up to ' + c[a.id] + ' ' + monthName(m, true); });
  if(!here.length) return 'Partly in: no statement for ' + monthName(m) + ' yet.';
  return 'Partly in: ' + here.join(', ') + ', the others not in yet.';
}
/* the average of up to six earlier complete months, once there are three */
function usual(m){
  if(!complete(m)) return null;
  var before = months().filter(function(x){ return x < m && complete(x); }).slice(-6);
  if(before.length < 3) return null;
  var u = {n:before.length, spent:0, by:Object.create(null)};
  before.forEach(function(x){
    var s = monthStats(x);
    u.spent += s.spent;
    Object.keys(s.by).forEach(function(c){ u.by[c] = (u.by[c] || 0) + s.by[c]; });
  });
  u.spent = Math.round(u.spent / before.length);
  Object.keys(u.by).forEach(function(c){ u.by[c] = Math.round(u.by[c] / before.length); });
  return u;
}
function against(now, then){
  var d = Math.round(now - then);
  return Math.abs(d) < 100 ? 'as usual' : money(Math.abs(d)) + (d > 0 ? ' more' : ' less');
}
function spentLine(m){
  if(!complete(m)) return 'So far. Not compared until the month is in.';
  var u = usual(m), s = monthStats(m);
  if(!u) return 'A usual month shows after three months.';
  var a = against(s.spent, u.spent);
  return a === 'as usual' ? 'About the same as usual' : a + ' than usual';
}
/* categories of a month that count as spent, largest first */
function catRows(m){
  var s = monthStats(m), u = usual(m);
  var names = allCats().concat(['Not sorted']).filter(function(c){ return counts(c) && (s.by[c] || (u && u.by[c])); });
  return names.map(function(c){ return {name:c, amt:s.by[c] || 0, usual:u ? u.by[c] || 0 : null}; }).sort(function(a, b){ return b.amt - a.amt; });
}
function sideNames(){ return DB.cats.filter(function(c){ return !c.counts; }).map(function(c){ return c.name; }); }
/* payees of a set of transactions, with their totals */
function byPayee(list){
  var m = {};
  list.forEach(function(t){
    if(!hasCategory(t)) return;
    var x = m[t.payee] || (m[t.payee] = {id:t.payee, name:payeeOf(t).name, amt:0, n:0});
    x.amt += t.dir === 'out' ? t.amt : -t.amt; x.n++;
  });
  return Object.keys(m).map(function(k){ return m[k]; }).sort(function(a, b){ return b.amt - a.amt; });
}
function payments(pid){ return DB.tx.filter(function(t){ return t.payee === pid; }).sort(newest); }
function outTo(pid){ return payments(pid).filter(function(t){ return t.dir === 'out'; }); }

/* repeats monthly: once or twice a month, much the same amount, in three of the last four complete months */
function monthlySet(){
  var last = months().filter(complete).slice(-4), per = {}, out = {};
  DB.tx.forEach(function(t){
    if(t.dir !== 'out' || last.indexOf(monthOf(t)) < 0) return;
    var p = per[t.payee] || (per[t.payee] = {});
    (p[monthOf(t)] || (p[monthOf(t)] = [])).push(t.amt);
  });
  Object.keys(per).forEach(function(id){
    if(!DB.payees[id].settled) return;
    var tot = Object.keys(per[id]).map(function(m){ return per[id][m]; });
    if(tot.length < 3 || tot.some(function(a){ return a.length > 2; })) return;
    var firsts = tot.map(function(a){ return Math.max.apply(null, a); }).sort(function(a, b){ return a - b; });
    var mid = firsts[Math.floor(firsts.length / 2)];
    if(mid >= 500 && firsts.every(function(a){ return Math.abs(a - mid) <= mid * .25; })) out[id] = true;
  });
  return out;
}

/* a small payment to someone not yet placed */
function isSmall(t){ return t.dir === 'out' && t.amt <= 200 && !t.cat && !payeeOf(t).settled; }
/* one day's rows, with its small payments folded into one */
function foldDay(list){
  var small = list.filter(isSmall);
  if(small.length < 2) return list;
  return list.filter(function(t){ return !isSmall(t); }).concat([{fold:true, date:list[0].date, list:small}]);
}
function byDay(list){
  var days = [], at = {};
  list.forEach(function(t){ if(!at[t.date]){ at[t.date] = []; days.push({date:t.date, list:at[t.date]}); } at[t.date].push(t); });
  return days;
}
function whoList(){
  return Object.keys(DB.payees).map(function(id){ return DB.payees[id]; })
    .filter(function(p){ return p.kind === 'person' && !p.settled && !DB.skipped[p.id]; })
    .map(function(p){ var l = outTo(p.id); return {id:p.id, amt:sum(l), n:l.length}; })
    .filter(function(x){ return x.amt >= 1000; })
    .sort(function(a, b){ return b.amt - a.amt; }).slice(0, 10);
}
function searchList(q){
  var words = q.toLowerCase().split(/\s+/).filter(Boolean);
  return sorted().filter(function(t){
    var p = payeeOf(t);
    var hay = [title(t), p ? p.raw : '', t.note, t.printed.join(' '), account(t.acct).name, catOf(t) || (t.dir === 'transfer' ? 'transfer' : 'money in'), String(t.amt), money(t.amt)].join(' ').toLowerCase();
    return words.every(function(w){ return hay.indexOf(w) >= 0; });
  });
}

/* ---------- changes, each giving back its own undo ---------- */
function setCategory(t, cat, all){
  var p = payeeOf(t);
  if(!all){
    var was = t.cat; t.cat = cat === p.cat && p.settled ? null : cat;
    return function(){ t.cat = was; };
  }
  var oc = p.cat, os = p.settled, over = payments(p.id).filter(function(x){ return x.cat; }).map(function(x){ return [x, x.cat]; });
  p.cat = cat; p.settled = true; over.forEach(function(o){ o[0].cat = null; });
  return function(){ p.cat = oc; p.settled = os; over.forEach(function(o){ o[0].cat = o[1]; }); };
}
function placePayee(p, cat){
  var oc = p.cat, os = p.settled; p.cat = cat; p.settled = true;
  return function(){ p.cat = oc; p.settled = os; };
}
function addCategory(name){
  DB.cats.push({name:name, counts:true});
  return function(){ DB.cats = DB.cats.filter(function(c){ return c.name !== name; }); };
}
function moveAll(from, to){
  var ps = Object.keys(DB.payees).map(function(k){ return DB.payees[k]; }).filter(function(p){ return p.cat === from; });
  var ts = DB.tx.filter(function(t){ return t.cat === from; });
  ps.forEach(function(p){ p.cat = to; }); ts.forEach(function(t){ t.cat = to; });
  return function(){ ps.forEach(function(p){ p.cat = from; }); ts.forEach(function(t){ t.cat = from; }); };
}
function notTransfer(t){
  var was = JSON.parse(JSON.stringify(t)), to = account(t.to), made = [];
  var pid = 'x' + t.id;
  DB.payees[pid] = {id:pid, name:to.name, kind:'bank', cat:catInfo('Other') ? 'Other' : 'Not sorted', settled:true, raw:to.name.toUpperCase(), upi:''};
  var other = {id:'t' + (++DB.seq), date:t.date, amt:t.amt, dir:'in', payee:pid, acct:t.to, ref:t.ref, cat:null, note:'', printed:[t.printed[1]]};
  t.dir = 'out'; t.payee = pid; t.printed = [t.printed[0]]; delete t.to; delete t.bill;
  DB.tx.push(other);
  return function(){
    Object.keys(t).forEach(function(k){ delete t[k]; }); Object.assign(t, was);
    DB.tx = DB.tx.filter(function(x){ return x !== other; }); delete DB.payees[pid];
  };
}
/* a stop solved: its account, its payments and how far its statement reaches */
function resolveStop(stop, counted){
  var wasStops = DB.stops.slice(), wasTx = DB.tx.slice(), wasAcc = DB.accounts.slice(), wasCover = JSON.stringify(DB.cover);
  DB.stops = DB.stops.filter(function(s){ return s !== stop; });
  if(counted){
    if(stop.kind === 'account') DB.accounts.push({id:stop.acct, name:stop.name, kind:stop.type, last:'4417'});
    stop.add.forEach(function(a){ DB.tx.push(Object.assign({id:'t' + (++DB.seq), ref:a.printed[0].replace(/\D/g, '').slice(0, 12), cat:null, note:''}, a)); });
    DB.cover['2026-12'][stop.acct] = stop.upto;
  }
  return function(){ DB.stops = wasStops; DB.tx = wasTx; DB.accounts = wasAcc; DB.cover = JSON.parse(wasCover); };
}

/* used by the checks: in every month, Spent is the sum of the categories listed */
function verifyMonths(){
  return months().map(function(m){
    var s = monthStats(m), rows = catRows(m), a = rows.reduce(function(x, r){ return x + r.amt; }, 0);
    return {m:m, spent:s.spent, rows:a, ok:s.spent === a, count:s.list.length};
  });
}
