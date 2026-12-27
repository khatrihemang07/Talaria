'use strict';
/* The main screen: two quiet strips, one table (compact rows on the phone) and the live view. */

/* ---------- columns ---------- */
function updatedTs(j){ return j.ts; }
/* added on the day of the first attempt or a little before, never after the last change. Worked out here: the sample jobs are shared. */
function setAdded(j){
  if(j.addedDay != null) return j;
  var first = j.attempts.reduce(function(d, a){ return Math.max(d, a.day); }, j.day);
  j.addedDay = first + (j.seq % 6 === 0 ? 2 : j.seq % 5 === 0 ? 1 : 0);
  j.addedMin = j.addedDay > first ? 600 + j.seq % 400 : Math.max(0, Math.min.apply(null, [j.min].concat(j.attempts.filter(function(a){ return a.day === first; }).map(function(a){ return a.min; }))) - 4);
  return j;
}
function addedDay(j){ return setAdded(j).addedDay; }
function addedMin(j){ return setAdded(j).addedMin; }
function addedTs(j){ return -addedDay(j) * 1440 + addedMin(j); }
function when(off, min){ return off === 0 ? hhmm(min) : off === 1 ? 'Yesterday' : shortDate(off); }
function seconds(j){ return j.attempts.reduce(function(n, a){ return n + a.sec; }, 0); }
function dollars(j){ return j.attempts.reduce(function(n, a){ return n + a.usd; }, 0); }
function payTop(j){ var m = j.facts && j.facts.pay && j.facts.pay.match(/(\d+) lakh/); return m ? +m[1] : null; }
function known(j, k){ return named(j) && j.facts ? j.facts[k] || '' : ''; }
function metOf(j){ return j.fit && named(j) ? fitCount(j).met : null; }
function appliedOn(j){ return j.kind === 'applied' ? j.day : null; }
function companyOf(j){ return named(j) ? j.company : 'Not read yet'; }
function titleOf(j){ return named(j) ? j.title : j.host.replace('www.',''); }
var WORDS = ['A to Z','Z to A'], NEWEST = ['Oldest first','Newest first'], LOW = ['Lowest first','Highest first'];
/* sort: the value it is ordered by. filter: the word it is filed under, or its day, or its text. */
var COLS = [
  {id:'job', label:'Job', w:'minmax(200px,1.1fr)', px:200, order:['Company A to Z','Company Z to A'], sort:function(j){ return companyOf(j) + ' ' + titleOf(j); }, list:companyOf, listName:'Company'},
  {id:'state', label:'State', w:'132px', px:132, order:WORDS, sort:stateName, list:stateName, listName:'State'},
  {id:'what', label:'What happened', w:'minmax(240px,1.9fr)', px:240, order:WORDS, sort:story, text:story},
  {id:'added', label:'Added', w:'78px', px:78, order:NEWEST, sort:addedTs, date:addedDay},
  {id:'updated', label:'Updated', w:'84px', px:84, order:NEWEST, sort:updatedTs, date:function(j){ return j.day; }},
  {id:'applied', label:'Applied on', w:'104px', px:104, extra:true, order:NEWEST, sort:function(j){ return appliedOn(j) == null ? null : j.ts; }, date:appliedOn, cell:function(j){ return appliedOn(j) == null ? '' : when(j.day, j.min); }},
  {id:'place', label:'Place', w:'104px', px:104, extra:true, order:WORDS, sort:function(j){ return known(j, 'place') || null; }, list:function(j){ return known(j, 'place') || 'Not said'; }, cell:function(j){ return known(j, 'place'); }},
  {id:'pay', label:'Pay', w:'118px', px:118, extra:true, order:LOW, sort:payTop, list:function(j){ var p = payTop(j); return p == null ? 'Not said' : p < 20 ? 'Up to under 20 lakh' : p < 26 ? 'Up to 20 to 25 lakh' : 'Up to 26 lakh or more'; }, cell:function(j){ return known(j, 'pay'); }},
  {id:'exp', label:'Experience', w:'118px', px:118, extra:true, order:LOW, sort:function(j){ var m = known(j, 'exp').match(/\d+/); return m ? +m[0] : null; }, list:function(j){ return known(j, 'exp') || 'Not said'; }, cell:function(j){ return known(j, 'exp'); }},
  {id:'fit', label:'Fit', w:'86px', px:86, extra:true, order:LOW, sort:metOf, list:function(j){ var m = metOf(j); return m == null ? 'Not known' : m + ' of 6'; }, cell:function(j){ var m = metOf(j); return m == null ? '' : m + ' of 6'; }},
  {id:'attempts', label:'Attempts', w:'100px', px:100, extra:true, order:LOW, sort:function(j){ return j.attempts.length; }, list:function(j){ return String(j.attempts.length); }, cell:function(j){ return j.attempts.length ? String(j.attempts.length) : ''; }},
  {id:'site', label:'Site', w:'116px', px:116, extra:true, order:WORDS, sort:function(j){ return j.site && named(j) ? siteOf(j) : null; }, list:function(j){ return j.site && named(j) ? siteOf(j) : 'Not known'; }, cell:function(j){ return j.site && named(j) ? siteOf(j) : ''; }},
  {id:'time', label:'Time taken', w:'112px', px:112, extra:true, order:['Shortest first','Longest first'], sort:function(j){ return seconds(j) || null; }, list:function(j){ var s = seconds(j); return !s ? 'No attempts' : s < 60 ? 'Under 1 min' : s < 180 ? '1 to 3 min' : 'Over 3 min'; }, cell:function(j){ return seconds(j) ? durText(seconds(j)) : ''; }},
  {id:'cost', label:'AI cost', w:'92px', px:92, extra:true, order:LOW, sort:function(j){ return dollars(j) || null; }, list:function(j){ var d = dollars(j); return !d ? 'Nothing' : d < .1 ? 'Under $0.10' : d < .3 ? '$0.10 to $0.30' : 'Over $0.30'; }, cell:function(j){ return dollars(j) ? money(dollars(j)) : ''; }}
];
function col(id){ return COLS.filter(function(c){ return c.id === id; })[0]; }
function shownCols(){ return COLS.filter(function(c){ return !c.extra || S.cols.indexOf(c.id) >= 0; }); }

/* ---------- what is listed ---------- */
var STAGES = [['ready','Ready','Ready to start'],['queued','Queued','Queued'],['needs','Needs you','Needs you'],['applied','Applied','Applied'],['over','Over','Over']];
function bucket(j){
  var s = stageOf(j), r = replied(j);
  return s === 'next' ? 'queued' : s === 'done' ? (j.kind === 'applied' && !(r && r.t === 'rejected') ? 'applied' : 'over') : s;
}
function columnOn(c){
  var f = S.cf[c.id]; if(!f) return false;
  return c.list ? f.values.length > 0 : c.date ? !!(f.preset || f.from || f.to) : !!f.text;
}
function filtered(){ return !!(S.q || S.stage || S.day !== null || COLS.some(columnOn)); }
function clearFilters(){ S.q = ''; S.stage = null; S.day = null; S.cf = {}; S.fold = {}; }
function dayOfInput(s){ return Math.round((Date.UTC(2026, 11, 24) - Date.parse(s)) / 864e5); }
function inDates(off, f){
  if(off == null) return false;
  if(f.preset) return f.preset === 'today' ? off === 0 : off >= 0 && off < Number(f.preset);
  return (!f.from || off <= dayOfInput(f.from)) && (!f.to || off >= dayOfInput(f.to));
}
/* skip: leave that one filter out, for the counts beside its own choices */
function matches(j, skip){
  if(!/stage/.test(skip) && S.stage && bucket(j) !== S.stage) return false;
  if(!/day/.test(skip) && S.day !== null && j.day !== S.day) return false;
  for(var i = 0; i < COLS.length; i++){
    var c = COLS[i]; if(c.id === skip || !columnOn(c)) continue;
    var f = S.cf[c.id];
    if(c.list && f.values.indexOf(c.list(j)) < 0) return false;
    if(c.date && !inDates(c.date(j), f)) return false;
    if(c.text && c.text(j).toLowerCase().indexOf(f.text.toLowerCase()) < 0) return false;
  }
  if(!S.q) return true;
  var t = ((named(j) ? j.company + ' ' + j.title : j.url) + ' ' + stateName(j) + ' ' + story(j)).toLowerCase();
  return S.q.toLowerCase().split(/\s+/).every(function(w){ return t.indexOf(w) >= 0; });
}
function bySort(list){
  var c = col(S.sort.col), d = S.sort.dir;
  return list.slice().sort(function(a, b){
    var x = c.sort(a), y = c.sort(b);
    if(x == null || y == null) return (x == null) - (y == null) || b.ts - a.ts;   /* unknown goes last either way */
    return (typeof x === 'string' ? x.localeCompare(y) : x - y) * d || b.ts - a.ts;
  });
}
/* a group's own order: the oldest wait first, the queue and Ready as the user left them */
function ownOrder(key, list){
  if(key === 'needs') return list.slice().sort(function(a, b){ return a.ts - b.ts; });
  if(key === 'ready') return list;
  if(key === 'queued'){ var rank = {running:0, queued:1, trouble:2}; return list.slice().sort(function(a, b){ return rank[a.kind] - rank[b.kind]; }); }
  return list.slice().sort(function(a, b){ return b.ts - a.ts; });
}
function groups(){
  var all = JOBS.filter(function(j){ return matches(j); }), out = [];
  function push(key, name, list){ if(list.length) out.push({key:key, name:name, jobs:S.sort ? bySort(list) : ownOrder(key, list)}); }
  if(S.group === 'stage') ['needs','ready','queued','applied','over'].forEach(function(k){
    push(k, STAGES.filter(function(s){ return s[0] === k; })[0][2], all.filter(function(j){ return bucket(j) === k; }));
  });
  else if(S.group === 'date'){
    var days = {}; all.forEach(function(j){ (days[j.day] = days[j.day] || []).push(j); });
    Object.keys(days).map(Number).sort(function(a, b){ return a - b; }).forEach(function(d){ push('d' + d, dayLabel(d), days[d]); });
  } else push('all', '', all);
  return out;
}
function openGroup(key){ return S.fold[key] === undefined ? key !== 'over' || filtered() : !S.fold[key]; }
/* arrows and dragging only while a group shows its own whole order */
function canOrder(key){ return S.group === 'stage' && !S.sort && !filtered() && (key === 'ready' || key === 'queued'); }

/* ---------- live button and live view ---------- */
function livePill(){
  var r = running();
  if(!r && !S.paused) return null;
  var who = r ? (named(r) ? r.company : r.host.replace('www.','')) : '';
  return h('button.lpill', {'data-f':'live-pill', 'aria-haspopup':'dialog', 'aria-label':r ? 'Applying to ' + who + ', watch it' : 'The queue is paused, show it', onclick:openLive},
    r ? h('span.pulse', {'aria-hidden':'true'}) : icon('pause'),
    r ? h('b', {text:who}) : h('b', {text:'Paused'}),
    r && h('span.num', {'data-live':'time', text:runTime()}));
}
function liveParts(l){
  var r = running(), last, out = [];
  /* remember what was watched, so that its end is said when it ends or the next one starts */
  if(l.shown && (!r || r.id !== l.shown)) l.before = l.shown;
  l.shown = r ? r.id : null;
  last = l.before && (!r || r.id !== l.before) ? find(l.before) : null;
  if(last) out.push(h('div.ended', {role:'status'},
    h('div.grow', null, h('b', {text:fullLabel(last) + ': ' + stateName(last).toLowerCase() + '.'}), h('p', {text:story(last)})),
    btn('Open the job', function(){ closeLayer(l); openJob(last.id); }, '', {'data-f':'live-ended'})));
  if(!r){
    var n = queue().length;
    out.push(S.paused ? h('div.idle', null, h('h2', {text:'The queue is paused'}), h('p', {text:n ? n + (n === 1 ? ' job is' : ' jobs are') + ' waiting. Nothing starts until you resume.' : 'Nothing is waiting.'}), btn('Resume queue', togglePause, '.primary', {'data-main':true, 'data-f':'live-resume'}))
      : h('div.idle', null, h('h2', {text:n ? 'The next job starts in a moment' : 'Nothing is running'}), !n && h('p', {text:'Start a job to watch it here.'})));
    return out;
  }
  out.push(h('div.watching', null,
    h('div.wleft', null, h('div.ptitle', null, h('h2', {text:named(r) ? r.title : label(r)}), h('p.sub', {text:(named(r) ? r.company : 'Not read yet') + (queue().length ? ' · ' + queue().length + ' queued after it' : '')})),
      h('p.said', {'data-live':'step', 'aria-live':'polite', text:stepNow()}),
      h('div.screen', {'data-live':'art', html:pageArt(r, frame())}),
      h('div.meters', null, h('span', null, h('small', {text:'Time'}), h('b', {'data-live':'time', text:runTime()})), h('span', null, h('small', {text:'AI cost'}), h('b', {'data-live':'cost', text:runCost()})), h('span', null, h('small', {text:'Page'}), h('b', {'data-live':'page', text:pageNo() || 'Posting'})), h('span.grow'),
        S.paused && btn('Resume queue', togglePause, '', {'data-f':'live-resume'}), btn('Stop', stopJob, '', {'data-f':'view-stop'})),
      h('p.sub', {text:S.paused ? 'The queue pauses after this job.' : 'Stop ends this attempt and keeps the job.'})),
    h('div.wright', null, actionList('live-' + r.id + '-' + r.attempts.length, actsSoFar()), sec('Messages', messageBox(r, 'l')))));
  return out;
}
var LIVE = null;
function openLive(){
  if(LIVE && stack.indexOf(LIVE) >= 0) return;
  closeAll();
  LIVE = openLayer('modal wide live1', 'Live view', function(l){
    var grab = h('div.grab', {'aria-hidden':'true'}), hd = h('header.mh', null, tile('apply'), h('b', {text:'Live view'}), h('span.pos'), ibtn('Close', 'close', function(){ closeLayer(l); }));
    var was = l.node.querySelector('.livesteps'), at = was && was.scrollTop + was.clientHeight < was.scrollHeight - 8 ? was.scrollTop : null;
    var parts = liveParts(l);
    add(clear(l.node), [grab, hd, h('div.mbody', null, h('div.mc', null, parts))]);
    sheetSwipe(l, [grab, hd]);
    var steps = l.node.querySelector('.livesteps'); if(steps) steps.scrollTop = at === null ? steps.scrollHeight : at;
  });
  LIVE.node.focus({preventScroll:true});
}
/* a new step redraws the open view only, keeping what is being typed */
function redrawLive(){
  var l = LIVE; if(!l || stack.indexOf(l) < 0) return;
  var a = document.activeElement, key = l.node.contains(a) && a.getAttribute('data-f'), sel = a.selectionStart != null ? [a.selectionStart, a.selectionEnd] : null;
  var body = l.node.querySelector('.mbody'), top = body ? body.scrollTop : 0;
  l.draw(l);
  l.node.querySelector('.mbody').scrollTop = top;
  if(key){ focusKey(key); if(sel && document.activeElement.setSelectionRange && document.activeElement.tagName !== 'BUTTON') document.activeElement.setSelectionRange(sel[0], sel[1]); }
}

/* ---------- the two strips ---------- */
var LASTWEEK = 4;
function monday(w){ return 3 + 7 * w; }
function strips(){
  var stages = h('div.stages', {role:'group', 'aria-label':'Stages'}, STAGES.map(function(s){
    var n = JOBS.filter(function(j){ return bucket(j) === s[0] && matches(j, 'stage'); }).length;
    return h('button.stage', {'aria-pressed':String(S.stage === s[0]), 'data-f':'stage-' + s[0], onclick:function(){ S.stage = S.stage === s[0] ? null : s[0]; delete S.fold[s[0]]; refresh(); }}, h('span', {text:s[1]}), h('b', {text:String(n)}));
  }));
  var days = h('div.week', {role:'group', 'aria-label':'Week of ' + shortDate(monday(S.week))},
    ibtn('Earlier week', 'back', function(){ S.week++; refresh(); }, {'data-f':'week-prev', disabled:S.week >= LASTWEEK}),
    h('div.days', null, [0,1,2,3,4,5,6].map(function(i){
      var off = monday(S.week) - i, future = off < 0, n = JOBS.filter(function(j){ return j.day === off && matches(j, 'day'); }).length, d = dateOf(off);
      /* the number is what pressing the day shows */
      return h('button.dcell' + (off === 0 ? '.today' : ''), {'data-f':'day-' + off, disabled:future, 'aria-pressed':future ? null : String(S.day === off), 'aria-current':off === 0 ? 'date' : null,
        'aria-label':dayName(off) + (future ? ', still to come' : ', ' + n + (n === 1 ? ' job' : ' jobs')), onclick:function(){ S.day = S.day === off ? null : off; refresh(); }},
        h('span', {text:(phone() ? WD[d.getUTCDay()].slice(0,2) : WD[d.getUTCDay()]) + ' ' + d.getUTCDate()}), h('b', {text:future ? '' : String(n)}));
    })),
    ibtn('Later week', 'chevron', function(){ S.week--; refresh(); }, {'data-f':'week-next', disabled:S.week <= 0}));
  return h('div.overview', null, stages, days);
}

/* ---------- one line above the table ---------- */
function setGroup(v){ S.group = v; S.fold = {}; refresh(); }
function groupSeg(){
  var o = [['stage','Stage'],['date','Date'],['none','None']];
  return h('div.groupby', null, h('span.sub', {text:'Group'}), h('div.seg', {role:'radiogroup', 'aria-label':'Group'}, o.map(function(x, i){
    return h('button', {role:'radio', 'aria-checked':String(S.group === x[0]), tabindex:S.group === x[0] ? '0' : '-1', 'data-f':'group-' + x[0], text:x[1], onclick:function(){ setGroup(x[0]); },
      onkeydown:function(e){ if(!/^Arrow/.test(e.key)) return; e.preventDefault(); var n = o[(i + (/Right|Down/.test(e.key) ? 1 : 2)) % 3][0]; setGroup(n); focusKey('group-' + n); }});
  })));
}
function toolbar(){
  var n = COLS.filter(columnOn).length;
  return h('div.toolbar', null,
    h('label.searchbox', null, icon('search'), h('input.field', {type:'search', placeholder:'Search jobs', 'aria-label':'Search jobs', value:S.q, 'data-f':'q', oninput:function(e){ S.q = e.target.value; drawResults(); }})),
    phone() ? h('button.btn', {'data-f':'sheet', 'aria-haspopup':'dialog', onclick:openSheet}, icon('filter'), 'Sort and filter', n ? h('span.fn', {text:String(n)}) : null) : groupSeg(),
    h('button.btn.plain.clearf', {'data-f':'clear', text:'Clear filters', hidden:!filtered(), onclick:function(){ clearFilters(); refresh(); focusKey('q'); }}));
}

/* ---------- one column's sort and filter ---------- */
function sortButtons(c){
  return h('div.sorts', {role:'group', 'aria-label':'Sort'}, [1,-1].map(function(d){
    var on = S.sort && S.sort.col === c.id && S.sort.dir === d;
    return h('button.opt', {'aria-pressed':String(!!on), 'data-f':'sort-' + c.id + d, onclick:function(){ S.sort = on ? null : {col:c.id, dir:d}; refresh(); }}, h('span', {text:c.order[d === 1 ? 0 : 1]}), on && icon('check'));
  }));
}
function filterBody(c){
  var f = S.cf[c.id] || (S.cf[c.id] = c.list ? {values:[]} : c.date ? {} : {text:''});
  if(c.text) return h('label.fsel', null, h('span.label', {text:'Contains'}), h('input.field', {value:f.text, 'data-f':'ft-' + c.id, oninput:function(e){ f.text = e.target.value; refresh(); }}));
  if(c.date){
    var preset = function(v, t){ var on = (f.preset || '') === v && !f.from && !f.to; return h('button.opt', {'aria-pressed':String(on), 'data-f':'fd-' + c.id + v, onclick:function(){ f.preset = v; f.from = f.to = ''; refresh(); }}, h('span', {text:t}), on && icon('check')); };
    var date = function(k, t){ return h('label.fsel', null, h('span.label', {text:t}), h('input.field', {type:'date', value:f[k] || '', 'data-f':'f' + k + '-' + c.id, onchange:function(e){ f[k] = e.target.value; f.preset = ''; refresh(); }})); };
    return h('div.opts', null, preset('', 'Any time'), preset('today', 'Today'), preset('7', 'Last 7 days'), preset('30', 'Last 30 days'), h('div.range', null, date('from', 'From'), date('to', 'To')));
  }
  var counts = {};
  JOBS.forEach(function(j){ var v = c.list(j); if(!(v in counts)) counts[v] = 0; if(matches(j, c.id)) counts[v]++; });
  var values = Object.keys(counts).sort(function(a, b){ return a.localeCompare(b, 'en', {numeric:true}); });
  var rows = values.map(function(v){
    return h('label.check2', {'data-v':v.toLowerCase()}, h('input', {type:'checkbox', checked:f.values.indexOf(v) >= 0, 'data-f':'fv-' + c.id + '-' + slug(v), onchange:function(e){
      if(e.target.checked) f.values.push(v); else f.values.splice(f.values.indexOf(v), 1); refresh(); }}), h('span.grow', {text:v}), h('span.n', {text:String(counts[v])}));
  });
  var list = h('div.clist', {role:'group', 'aria-label':c.listName || c.label}, rows);
  function narrow(q){ rows.forEach(function(r){ r.hidden = r.getAttribute('data-v').indexOf(q.toLowerCase()) < 0; }); }
  var key = 'find-' + c.id, search = values.length > 8 && h('input.field', {type:'search', placeholder:'Find a ' + (c.listName || c.label).toLowerCase(), 'aria-label':'Find a ' + (c.listName || c.label).toLowerCase(), 'data-f':key, value:S.drafts[key] || '', oninput:function(e){ S.drafts[key] = e.target.value; narrow(e.target.value); }});
  if(search) narrow(S.drafts[key] || '');
  return h('div.opts', null, search, list);
}
/* a popover under its button */
function popover(cls, name, key, fill){
  var l = openLayer('pop ' + cls, name, function(l){
    var list = l.node.querySelector('.clist'), top = list ? list.scrollTop : 0;
    add(clear(l.node), fill(l));
    var a = document.querySelector('[data-f="' + key + '"]');
    if(a){
      var d = $('device').getBoundingClientRect(), r = a.getBoundingClientRect(), w = l.node.offsetWidth;
      l.node.style.maxHeight = (d.height - 16) + 'px';
      var y = Math.max(8, Math.min(r.bottom - d.top + 4, d.height - l.node.offsetHeight - 8));
      l.node.style.top = y + 'px'; l.node.style.left = Math.max(8, Math.min(r.left - d.left, d.width - w - 8)) + 'px';
    }
    list = l.node.querySelector('.clist'); if(list) list.scrollTop = top;
  });
  var first = l.node.querySelector('button, input'); if(first) first.focus({preventScroll:true});
  return l;
}
function openColumn(c){
  popover('colmenu', c.label, 'col-' + c.id, function(l){
    var sorted = S.sort && S.sort.col === c.id;
    return [sortButtons(c), sorted && h('button.link', {text:'Remove the sort', 'data-f':'unsort', onclick:function(){ S.sort = null; refresh(); }}),
      h('div.fpart', null, h('h3', {text:'Filter' + (c.listName ? ' by ' + c.listName.toLowerCase() : '')}), filterBody(c)),
      h('div.actions', null, btn('Done', function(){ closeLayer(l); }, '.primary', {'data-main':true}),
        columnOn(c) && btn('Clear this filter', function(){ delete S.cf[c.id]; delete S.drafts['find-' + c.id]; refresh(); }, '.plain', {'data-f':'unfilter'}))];
  });
}
function openColumns(){
  popover('colpick', 'Columns', 'columns', function(){
    return [h('h3', {text:'More columns'}), h('div.opts', null, COLS.filter(function(c){ return c.extra; }).map(function(c){
      return h('label.check2', null, h('input', {type:'checkbox', checked:S.cols.indexOf(c.id) >= 0, 'data-f':'show-' + c.id, onchange:function(e){
        if(e.target.checked) S.cols.push(c.id); else { S.cols.splice(S.cols.indexOf(c.id), 1); delete S.cf[c.id]; if(S.sort && S.sort.col === c.id) S.sort = null; }
        refresh(); }}), h('span.grow', {text:c.label}));
    }))];
  });
}
/* the phone's one sheet: the same grouping, sorts and filters */
function openSheet(){
  var l = openLayer('modal sheet', 'Sort and filter', function(l){
    var body = l.node.querySelector('.mbody'), top = body ? body.scrollTop : 0;
    var grab = h('div.grab', {'aria-hidden':'true'}), hd = h('header.mh', null, h('b', {text:'Sort and filter'}), h('span.pos'), ibtn('Close', 'close', function(){ closeLayer(l); }));
    var sorts = [['','Each group’s own order']].concat([].concat.apply([], COLS.map(function(c){ return [1,-1].map(function(d){ return [c.id + ':' + d, c.label + ', ' + c.order[d === 1 ? 0 : 1]]; }); })));
    var cur = S.sort ? S.sort.col + ':' + S.sort.dir : '', count = JOBS.filter(function(j){ return matches(j); }).length;
    add(clear(l.node), [grab, hd, h('div.mbody', null, h('div.mc', null, groupSeg(),
      h('label.fsel', null, h('span.label', {text:'Sort'}), h('select.field', {'data-f':'sheet-sort', onchange:function(e){ var v = e.target.value.split(':'); S.sort = v[1] ? {col:v[0], dir:Number(v[1])} : null; refresh(); }},
        sorts.map(function(o){ var x = h('option', {value:o[0], text:o[1]}); if(o[0] === cur) x.selected = true; return x; }))),
      h('div.folds', null, COLS.map(function(c){
        var d = h('details', {open:!!S.fold['f' + c.id], ontoggle:function(){ S.fold['f' + c.id] = d.open; }}, h('summary', {'data-f':'sec-' + c.id}, h('span', {text:c.listName || c.label}), columnOn(c) && h('span.on', {text:'On'})), filterBody(c));
        return d;
      })))),
      h('footer.mf', null, btn('Show ' + count + (count === 1 ? ' job' : ' jobs'), function(){ closeLayer(l); }, '.primary', {'data-main':true, 'data-f':'sheet-done'}), btn('Clear filters', function(){ clearFilters(); refresh(); }, '', {'data-f':'sheet-clear'}))]);
    sheetSwipe(l, [grab, hd]);
    l.node.querySelector('.mbody').scrollTop = top;
  });
  l.node.focus({preventScroll:true});
}

/* ---------- the table ---------- */
/* the Added column already says when a link came in */
function whatCell(j){ return j.kind === 'ready' ? story(j).replace(/^Not started, added [^·]*?( ·|$)/, 'Not started$1') : story(j); }
function stateCell(j){ var m = mark(j); return h('span.st.' + m.tone, null, icon(m.icon), h('span', {text:m.state})); }
function actionFor(j, key, i, n){
  if(stageOf(j) === 'needs') return h('button.act', {text:actName(j), 'data-f':'act-' + j.id, 'aria-label':actName(j) + ': ' + fullLabel(j), onclick:function(){ doAct(j); }});
  if(j.kind === 'stopped') return h('button.act', {text:'Start again', 'data-f':'act-' + j.id, 'aria-label':'Start again: ' + fullLabel(j), onclick:function(){ j.outcome = 'applied'; startJobs([j]); }});
  if((j.kind === 'ready' || j.kind === 'queued') && canOrder(key)){
    var list = peers(j), at = list.indexOf(j);
    return h('span.arrows', null, dragGrip(j),
      ibtn('Move up: ' + label(j), 'up', function(){ reorder(j, -1); }, {'data-f':'up-' + j.id, disabled:at === 0, title:'Move up'}),
      ibtn('Move down: ' + label(j), 'down', function(){ reorder(j, 1); }, {'data-f':'down-' + j.id, disabled:at === list.length - 1, title:'Move down'}));
  }
  return null;
}
function jobButton(j, kids){
  return h('button.jmain', {'data-f':'row-' + j.id, 'data-open':j.id, 'aria-haspopup':'dialog', onclick:function(){ openJob(j.id); }}, kids);
}
function tickBox(j){
  return h('label.tick', null, h('input', {type:'checkbox', checked:!!S.picked[j.id], 'data-f':'pick-' + j.id, 'aria-label':'Select ' + label(j), onchange:function(e){ if(e.target.checked) S.picked[j.id] = true; else delete S.picked[j.id]; refresh(); }}));
}
function open_(e, main){ if(!e.target.closest('button,label,input,.grip')) main.click(); }
function ticks(j, key){ return S.group === 'stage' && key === 'ready' && (j.kind === 'ready' || j.kind === 'stopped'); }
function tableRow(j, key){
  var main = jobButton(j, [h('b', {text:titleOf(j)}), h('span', {text:named(j) ? j.company : shortPath(j)})]);
  return h('div.tr', {role:'row', 'data-id':j.id, onclick:function(e){ open_(e, main); }}, shownCols().map(function(c){
    var kids;
    if(c.id === 'job') kids = [ticks(j, key) && tickBox(j), main];
    else if(c.id === 'state') kids = stateCell(j);
    else if(c.id === 'what') kids = h('span.one', {'data-live':j.kind === 'running' ? 'step' : null, text:whatCell(j)});
    else kids = h('span.one.quiet2', {text:c.id === 'added' ? when(addedDay(j), addedMin(j)) : c.id === 'updated' ? (j.kind === 'running' ? 'Now' : when(j.day, j.min)) : c.cell(j)});
    return h('div.td.c-' + c.id, {role:'cell'}, kids);
  }), h('div.td.c-act', {role:'cell'}, actionFor(j, key)));
}
function card(j, key){
  var main = jobButton(j, [h('b', {text:titleOf(j)}), h('span.co', {text:named(j) ? j.company : shortPath(j)}), h('span.say', {'data-live':j.kind === 'running' ? 'step' : null, text:story(j)})]);
  var t = ticks(j, key);
  return h('div.mrow' + (t ? '.ticking' : ''), {'data-id':j.id, onclick:function(e){ open_(e, main); }}, t && tickBox(j), main,
    h('div.mfoot', null, stateCell(j), h('span.quiet2', {text:j.kind === 'running' ? 'Now' : when(j.day, j.min)}), h('span.grow'), actionFor(j, key)));
}
function picked(){ return inStage('ready').filter(function(j){ return S.picked[j.id]; }); }
function groupHead(g){
  var open = openGroup(g.key), tool = null;
  if(g.key === 'ready' && S.group === 'stage'){
    var p = picked(), links = g.jobs.filter(function(j){ return j.kind === 'ready'; });
    if(p.length || links.length) tool = btn('Start ' + (p.length || links.length), function(){ startJobs(p.length ? picked() : unstarted().filter(function(j){ return matches(j); })); }, '', {'data-f':'start-ready'});
  }
  if(g.key === 'queued' && S.group === 'stage') tool = btn(S.paused ? 'Resume' : 'Pause', togglePause, '.plain', {'data-f':'pause'});
  return h('div.ghead', {role:'row'}, h('div', {role:'cell'},
    h('button.gfold', {'aria-expanded':String(open), 'data-f':'group-' + g.key + '-fold', onclick:function(){ S.fold[g.key] = open; refresh(); }}, icon(open ? 'down' : 'chevron'), h('b', {text:g.name}), h('span.n', {text:String(g.jobs.length)})),
    tool));
}
function headCell(c){
  var sorted = S.sort && S.sort.col === c.id, on = columnOn(c);
  return h('div.th.c-' + c.id, {role:'columnheader', 'aria-sort':sorted ? (S.sort.dir === 1 ? 'ascending' : 'descending') : 'none'},
    h('button', {'data-f':'col-' + c.id, 'aria-haspopup':'dialog', 'aria-label':c.label + (sorted ? ', sorted ' + c.order[S.sort.dir === 1 ? 0 : 1] : '') + (on ? ', filtered' : ''), onclick:function(){ openColumn(c); }},
      h('span', {text:c.label}), sorted && icon(S.sort.dir === 1 ? 'up' : 'down'), on && h('span.fmark', null, icon('filter'))));
}
function emptyResult(){
  var said = [];
  if(S.q) said.push('Search “' + S.q + '”');
  if(S.stage) said.push('Stage: ' + STAGES.filter(function(s){ return s[0] === S.stage; })[0][1]);
  if(S.day !== null) said.push('Updated ' + dayName(S.day));
  COLS.filter(columnOn).forEach(function(c){ var f = S.cf[c.id]; said.push((c.listName || c.label) + ': ' + (c.list ? f.values.join(' or ') : c.text ? '“' + f.text + '”' : f.preset ? (f.preset === 'today' ? 'today' : 'last ' + f.preset + ' days') : [f.from && 'from ' + f.from, f.to && 'to ' + f.to].filter(Boolean).join(' '))); });
  return h('div.noresult', null, h('h2', {text:'No jobs match'}), h('ul', null, said.map(function(t){ return h('li', {text:t}); })), btn('Clear filters', function(){ clearFilters(); refresh(); focusKey('q'); }, '', {'data-f':'clear-empty'}));
}
function listResults(){
  var gs = groups(), flat = S.group === 'none';
  if(phone()){
    if(!gs.length) return emptyResult();
    return gs.map(function(g){ return h('section.pgroup', {'aria-label':g.name || 'Jobs'}, !flat && groupHead(g), (flat || openGroup(g.key)) && h('div.mlist', null, g.jobs.map(function(j){ return card(j, g.key); }))); });
  }
  var cols = shownCols(), tmpl = cols.map(function(c){ return c.w; }).join(' ') + ' 112px';
  var minw = cols.reduce(function(n, c){ return n + c.px; }, 112);
  var head = h('div.thead', {id:'thead', role:'rowgroup'}, h('div.tr', {role:'row'}, cols.map(headCell),
    h('div.th.c-act', {role:'columnheader'}, h('button', {'data-f':'columns', 'aria-haspopup':'dialog', onclick:openColumns}, icon('plus'), h('span', {text:'Columns'})))));
  var body = h('div.tbody', {id:'tbody', role:'rowgroup', onscroll:syncHead}, gs.length ? gs.map(function(g){
    return [!flat && groupHead(g), (flat || openGroup(g.key)) && g.jobs.map(function(j){ return tableRow(j, g.key); })];
  }) : emptyResult());
  return h('div.table', {role:'table', 'aria-label':'Jobs', style:'--cols:' + tmpl + ';--minw:' + minw + 'px'}, head, body);
}
function syncHead(){ var a = $('thead'), b = $('tbody'); if(a && b){ a.scrollLeft = b.scrollLeft; $('results').classList.toggle('wideleft', b.scrollLeft > 2); } }
function drawResults(){
  var box = $('results'); if(!box) return;
  add(clear(box), listResults());
  var o = $('col').querySelector('.overview'); if(o) o.replaceWith(strips());
  var c = $('col').querySelector('.clearf'); if(c) c.hidden = !filtered();
}

VIEWS.apply = function(){
  if(!JOBS.length) return {head:headBar('Auto Apply', '', null), body:emptyFirst()};
  var tools = [livePill(), !phone() && h('button.ibtn.new', {'data-f':'add', 'aria-label':'Add links', onclick:openAdd}, icon('plus'), h('span', {text:'Add links'}))];
  return {head:headBar('Auto Apply', '', tools), body:[strips(), toolbar(), h('div', {id:'results'}, listResults())]};
};
