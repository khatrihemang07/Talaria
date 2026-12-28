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

function signed(v){ return (v > 0 ? '+' : '') + short(v); }
function tipRows(tip, rows){
  rows.forEach(function(r){
    var row = h('div.trow2', null, r[2] ? h('i' + (r[2] === 'line' ? '.ln' : '')) : h('i.nokey'), h('span', {text:r[0]}), h('b', {text:r[1]}));
    if(r[2] && r[2] !== 'line') row.style.setProperty('--c', r[2]);
    add(tip, row);
  });
}

/* ---------- 2. four figures ---------- */
function against4(now, before){
  var d = now - before;
  return Math.abs(d) < 500 ? 'About the same as before' : money(Math.abs(d)) + (d > 0 ? ' more' : ' less') + ' than before';
}
function splitSentence(t){
  if(!t.moneyIn && !t.spent && !t.beside && !t.aside) return 'No money moved in this period.';
  if(t.left < 0) return money(-t.left) + ' more went out than came in.' + (t.aside > 0 ? ' ' + money(t.aside) + ' was still set aside, so the bank went down by ' + money(-t.stayed) + '.' : '');
  if(!t.aside) return 'All of the ' + money(t.left) + ' left over stayed in the bank.';
  if(t.stayed < 0) return money(t.aside) + ' was set aside, ' + money(-t.stayed) + ' more than was left over, so the bank went down by that.';
  return 'Of ' + money(t.left) + ' left over, ' + money(t.aside) + ' was set aside and ' + money(t.stayed) + ' stayed in the bank.';
}
function figureSection(span){
  var t = flow(rowsIn(span.from, span.to)), prior = spanBefore(span), was = prior && flow(rowsIn(prior.from, prior.to));
  function one(name, value, key){
    return h('div.hfig', null, h('dt', {text:name}), h('dd', null, h('b', {text:money(value)}), was ? h('small', {text:against4(value, was[key])}) : null));
  }
  return h('section.apart.figures', {'aria-label':'The whole period'},
    h('dl.hfigs', null, one('Money in', t.moneyIn, 'moneyIn'), one('Spent', t.spent, 'spent'), one('Loans', t.beside, 'beside'), one('Left over', t.left, 'left')),
    h('p.split-say', {text:splitSentence(t)}),
    h('p.sub.before', {text:prior ? 'Before is ' + spanText(prior) + '.' : 'No comparison: statements do not cover as long just before, in whole months.'}));
}

/* ---------- 3. one line chart ---------- */
/* net balance, or one account: every day up to 92 days, else each week and month end */
function dayBefore1(d){ var x = dateOf(d); x.setDate(x.getDate() - 1); return iso(x); }
function seriesOf(span, id){
  /* it starts from what the day before closed at, so the change is what the period did */
  var end = minDay(span.to, TODAY), total = daysFrom(span.from, end), daily = total < 92, days = [dayBefore1(span.from)];
  var u = id && units().filter(function(x){ return x.id === id; })[0];
  for(var i = 0; i <= total; i++){
    var x = dateOf(span.from); x.setDate(x.getDate() + i); var d = iso(x);
    if(daily || i % 7 === 0 || i === total || d === monthEnd(d.slice(0, 7))) days.push(d);
  }
  return days.map(function(d){
    if(!u){ var s = snapshot(d); return {day:d, amount:s.net, incomplete:s.behind.length + s.unknown.length > 0}; }
    var b = balanceOf(u, d);
    return {day:d, amount:b ? b.amount : null, incomplete:!!(b && b.asOf)};
  });
}
/* round steps: 1, 2, 2.5 or 5 of a power of ten */
function axisSteps(lo, hi, about){
  var raw = (hi - lo || 1) / (about || 4), pow = Math.pow(10, Math.floor(Math.log(raw) / Math.LN10));
  var size = [1, 2, 2.5, 5, 10].filter(function(m){ return m * pow >= raw; })[0] * pow;
  var out = [], from = Math.floor(lo / size) * size, to = Math.ceil(hi / size) * size;
  for(var v = from; v <= to + size / 2; v += size) out.push(Math.round(v));
  return out;
}
/* the frame both lines are drawn in; k is how much larger than usual the text is */
function chartFrame(box, o){
  var k = Math.max(1, parseFloat(getComputedStyle(box).fontSize) / (phone() ? 16.5 : 15));
  var W = box.clientWidth, H = Math.round((phone() ? 270 : 340) * Math.min(k, 1.25));
  var left = Math.round((phone() ? 40 : 52) * k), right = phone() ? 6 : Math.round(o.right * k);
  var top = Math.round(24 * k), bottom = Math.round(o.bottom * k);
  var steps = axisSteps(o.lo, o.hi, o.about), lo = steps[0], hi = steps[steps.length - 1];
  var f = {k:k, W:W, H:H, left:left, right:right, top:top, base:H - bottom, plot:W - left - right};
  f.y = function(v){ return f.base - (v - lo) / (hi - lo || 1) * (f.base - top); };
  f.text = function(x, y, str, cls, anchor, size){ return sv('text', {x:x, y:y, class:cls, 'text-anchor':anchor || 'middle', style:'font-size:' + (size || 12.5) * k + 'px', text:str}); };
  f.svg = sv('svg', {viewBox:'0 0 ' + W + ' ' + H, width:W, height:H, class:'chart lines', 'aria-hidden':'true'});
  steps.forEach(function(v){
    var y = Math.round(f.y(v)) + .5;
    f.svg.appendChild(sv('line', {x1:left, x2:W, y1:y, y2:y, class:v === 0 ? 'zero' : 'grid'}));
    f.svg.appendChild(f.text(left - 6, y + 4 * k, short(v), 'axis', 'end', 12));
  });
  return f;
}
function poly(points){ return points.map(function(p, i){ return (i ? 'L' : 'M') + p[0].toFixed(1) + ' ' + p[1].toFixed(1); }).join(''); }
/* runs of a line, told apart where it stops or turns from whole to incomplete */
function drawLine(svg, pts, cls){
  for(var i = 1; i < pts.length; i++){
    var a = pts[i - 1], b = pts[i]; if(!a || !b) continue;
    svg.appendChild(sv('path', {d:poly([[a.x, a.y], [b.x, b.y]]), class:cls + (a.dash || b.dash ? ' dash' : '')}));
  }
}
function mark(svg, p, shape, cls){
  svg.appendChild(shape === 'square' ? sv('rect', {x:p.x - 3.5, y:p.y - 3.5, width:7, height:7, class:cls}) : sv('circle', {cx:p.x, cy:p.y, r:4, class:cls}));
}

function inOutChart(box, list){
  var out = list.map(function(f){ return f.spent + f.beside; });
  var have = list.map(function(f){ return f.state !== 'none'; });
  var hi = Math.max.apply(null, list.map(function(f){ return f.moneyIn; }).concat(out, [1]));
  var n = list.length, k0 = Math.max(1, parseFloat(getComputedStyle(box).fontSize) / (phone() ? 16.5 : 15));
  var slot0 = (box.clientWidth - (phone() ? 46 : 52 + 76) * k0) / n;
  var figs = list.map(function(f){ return f.state === 'none' ? '·' : signed(f.left).replace('₹', phone() ? '' : '₹'); });
  var widest = Math.max.apply(null, figs.map(function(s){ return s.length; })) * 7.2 * k0;
  var rows = Math.min(3, Math.max(1, Math.ceil((widest + 4) / slot0)));
  var f = chartFrame(box, {lo:0, hi:hi, right:76, bottom:24 + 16 * rows + 4}), slot = f.plot / n;
  function x(i){ return f.left + slot * (i + .5); }
  function pts(values){ return list.map(function(m, i){ return have[i] ? {x:x(i), y:f.y(values[i]), dash:m.state === 'partly'} : null; }); }
  var ins = pts(list.map(function(m){ return m.moneyIn; })), outs = pts(out);
  /* the gap between the two, cut where they cross */
  for(var i = 1; i < n; i++){
    if(!have[i - 1] || !have[i]) continue;
    var a = ins[i - 1], b = ins[i], c = outs[i - 1], d = outs[i], g0 = c.y - a.y, g1 = d.y - b.y;
    var fill = function(points, over){ f.svg.appendChild(sv('path', {d:poly(points) + 'Z', class:over ? 'gap over' : 'gap'})); };
    if(g0 * g1 < 0){
      var t = g0 / (g0 - g1), cross = [a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t];
      fill([[a.x, a.y], cross, [c.x, c.y]], g0 < 0); fill([cross, [b.x, b.y], [d.x, d.y]], g1 < 0);
    } else fill([[a.x, a.y], [b.x, b.y], [d.x, d.y], [c.x, c.y]], g0 + g1 < 0);
  }
  drawLine(f.svg, outs, 'ln out'); drawLine(f.svg, ins, 'ln in');
  outs.forEach(function(p){ if(p) mark(f.svg, p, 'square', 'mk out'); });
  ins.forEach(function(p){ if(p) mark(f.svg, p, 'circle', 'mk in'); });
  /* each line named at its end */
  var last = have.lastIndexOf(true);
  if(last >= 0){
    /* the upper name a little high and the lower a little low, both kept above the foot */
    var inUp = ins[last].y <= outs[last].y;
    var up = inUp ? ins[last] : outs[last], down = inUp ? outs[last] : ins[last];
    var uy = up.y + (phone() ? -9 : 4), dy = down.y + (phone() ? 17 * f.k : 4);
    dy = Math.min(dy, f.base - 4); uy = Math.min(uy, dy - 16 * f.k);
    [[up, inUp ? 0 : 1, uy], [down, inUp ? 1 : 0, dy]].forEach(function(e){
      var name = (phone() ? ['In', 'Out'] : ['Money in', 'Money out'])[e[1]], cls = e[1] ? 'tag out' : 'tag in';
      f.svg.appendChild(phone() ? f.text(Math.min(e[0].x + 10, f.W - 2), e[2], name, cls, 'end') : f.text(e[0].x + 11, e[2], name, cls, 'start'));
    });
  }
  var short3 = slot >= 28 * f.k;
  list.forEach(function(m, i){
    f.svg.appendChild(f.text(x(i), f.base + 18 * f.k, short3 ? monthName(m.month, true) : monthName(m.month).charAt(0), 'mlabel'));
    f.svg.appendChild(f.text(x(i), f.base + (36 + 16 * (i % rows)) * f.k, figs[i], 'mfig' + (have[i] && m.left < 0 ? ' neg' : ''), 'middle', 12.5));
  });
  return {frame:f, points:list.map(function(m, i){
    var none = !have[i], over = m.left < 0, head = monthFull(m.month) + (m.state === 'partly' ? ', part of the month' : '');
    var value = none ? 'No statements' : over ? money(-m.left) + ' more out than in' : money(m.left) + ' left over';
    return {x:x(i), dots:none ? [] : [ins[i], outs[i]], head:head, value:value,
      rows:none ? [] : [['Money in', money(m.moneyIn), 'line'], ['Spent', money(m.spent)], ['Loans', money(m.beside)], ['Set aside', money(m.aside)], ['Stayed in the bank', money(m.stayed)]],
      said:head + ': ' + (none ? value : 'in ' + money(m.moneyIn) + ', out ' + money(out[i]) + ', ' + value),
      button:none ? null : 'Open ' + monthName(m.month) + ' on Overview',
      open:none ? null : function(){ S.month = S.tmonth = m.month; S.bday = null; goTab('overview'); focusKey('tab-overview'); }};
  })};
}

function balanceChart(box, span, series, owed){
  var known = series.filter(function(p){ return p.amount != null; });
  var values = known.map(function(p){ return p.amount; });
  var min = Math.min.apply(null, values), max = Math.max.apply(null, values), pad = (max - min || Math.abs(max) || 1000) * .12;
  var f = chartFrame(box, {lo:min >= 0 ? Math.max(0, min - pad) : min - pad, hi:max + pad, right:20, bottom:30, about:5});
  var end = minDay(span.to, TODAY), begin = series.length && series[0].amount != null ? series[0].day : span.from, total = daysFrom(begin, end) || 1;
  function x(day){ return f.left + 8 + (f.plot - 14) * Math.max(0, daysFrom(begin, day)) / total; }
  var pts = series.map(function(p){ return p.amount == null ? null : {x:x(p.day), y:f.y(p.amount), dash:p.incomplete, p:p}; });
  drawLine(f.svg, pts, 'ln bal' + (owed ? ' owed' : ''));
  /* first, last, highest and lowest, each said where it stands */
  var shown = pts.filter(Boolean), taken = [];
  var want = [shown.filter(function(p){ return p.p.amount === max; }).pop(), shown.filter(function(p){ return p.p.amount === min; })[0], shown[shown.length - 1], shown[0]];
  want.forEach(function(p, i){
    if(!p || want.indexOf(p) < i) return;
    var str = short(p.p.amount), w = str.length * 7.6 * f.k, at = p.x - w / 2 < f.left + 2 ? f.left + 2 : Math.min(p.x - w / 2, f.W - w - 2);
    var above = p.y - 10, below = p.y + 18 * f.k;
    var y = (i === 1 ? [below, above] : [above, below, above - 16 * f.k]).filter(function(y){
      return y > 10 * f.k && y < f.base - 3 && !taken.some(function(t){ return Math.abs(t.y - y) < 15 * f.k && at < t.x + t.w + 4 && t.x < at + w + 4; });
    })[0];
    mark(f.svg, p, 'circle', 'mk bal' + (owed ? ' owed' : ''));
    if(y == null) return;
    taken.push({x:at, y:y, w:w});
    f.svg.appendChild(f.text(at, y, str, 'vlabel', 'start', 13));
  });
  /* the days along the foot */
  var daily = daysFrom(span.from, end) < 92, lastX = -1e9;
  monthsOf(span).forEach(function(m){
    var from = m.month + '-01' < span.from ? span.from : m.month + '-01';
    if(from > end) return;
    var mid = daily ? from : iso(new Date((dateOf(from).getTime() + dateOf(minDay(monthEnd(m.month), end)).getTime()) / 2));
    var str = daily ? Number(from.slice(8)) + ' ' + monthName(m.month, true) : monthName(m.month, true), w = str.length * 7 * f.k;
    var at = Math.max(f.left + w / 2, Math.min(x(mid), f.W - w / 2));
    if(at - w / 2 < lastX + 6) return;
    lastX = at + w / 2;
    f.svg.appendChild(f.text(at, f.base + 20 * f.k, str, 'mlabel'));
  });
  return {frame:f, points:shown.map(function(p){
    var d = p.p.day, head = dayText(d) + (p.p.incomplete ? ', incomplete' : ''), value = money(p.p.amount) + (owed ? ' owed' : '');
    return {x:p.x, dots:[p], head:head, value:value, rows:[], said:head + ': ' + value, button:'Open Balances on ' + dayMid(d), open:function(){ openBalances(d); }};
  })};
}

/* reading a chart: a mouse moving, the arrow keys, or a finger dragging sideways */
function readable(box, made, under, live){
  var f = made.frame, points = made.points, at = -1, pointer = 'mouse';
  var guide = sv('g', {class:'guide'});
  f.svg.appendChild(guide);
  function clearGuide(){ while(guide.firstChild) guide.removeChild(guide.firstChild); }
  function hide(){ clearGuide(); hideTip(); }
  function read(i, say){
    at = Math.max(0, Math.min(points.length - 1, i));
    var p = points[at]; if(!p) return;
    clearGuide();
    guide.appendChild(sv('line', {x1:p.x, x2:p.x, y1:f.top - 6, y2:f.base, class:'vguide'}));
    p.dots.forEach(function(d){ guide.appendChild(sv('circle', {cx:d.x, cy:d.y, r:6, class:'ring'})); });
    var tip = $('ctip'); clear(tip);
    add(tip, [h('div.tsub', {text:p.head}), h('b', {text:p.value})]); tipRows(tip, p.rows); tip.hidden = false;
    var r = box.getBoundingClientRect(), edge = $('device').getBoundingClientRect(), w = tip.offsetWidth, hh = tip.offsetHeight;
    var left = r.left + p.x + 14; if(left + w > edge.right - 8) left = r.left + p.x - w - 14;
    /* above the chart under a finger, inside it otherwise */
    var y = pointer === 'touch' ? r.top - hh - 6 : r.top + f.top;
    tip.style.left = Math.max(edge.left + 8, left) + 'px'; tip.style.top = Math.max(edge.top + 8, y) + 'px';
    if(say) live.textContent = p.said;
    if(under) offer(p);
  }
  function offer(p){
    clear(under);
    if(p.button) add(under, h('button.btn', {text:p.button, 'data-f':'chart-open', onclick:function(){ hideTip(); p.open(); }}));
    else add(under, h('span.sub', {text:p.head + ': no statements'}));
  }
  function nearest(e){
    var x = e.clientX - box.getBoundingClientRect().left, best = 0;
    points.forEach(function(p, i){ if(Math.abs(p.x - x) < Math.abs(points[best].x - x)) best = i; });
    return best;
  }
  var before = -1, prompt = under && under.firstChild;
  box.addEventListener('pointerdown', function(e){ pointer = e.pointerType; before = at; read(nearest(e)); });
  box.addEventListener('pointermove', function(e){ pointer = e.pointerType; read(nearest(e)); });
  box.addEventListener('pointerleave', function(e){ if(e.pointerType === 'mouse') hide(); });
  /* the finger went on to scroll the page: nothing was read */
  box.addEventListener('pointercancel', function(){
    hide(); at = before;
    if(under){ if(at >= 0) offer(points[at]); else { clear(under); add(under, prompt); } }
  });
  box.addEventListener('click', function(e){ var p = points[nearest(e)]; if(pointer === 'mouse' && p && p.open){ hideTip(); p.open(); } });
  box.onkeydown = function(e){
    var to = e.key === 'ArrowRight' ? (at < 0 ? 0 : at + 1) : e.key === 'ArrowLeft' ? (at < 0 ? points.length - 1 : at - 1) : e.key === 'Home' ? 0 : e.key === 'End' ? points.length - 1 : null;
    if(to != null){ e.preventDefault(); e.stopPropagation(); pointer = 'key'; read(to, true); }
    else if(e.key === 'Enter' && points[at] && points[at].open){ e.preventDefault(); hideTip(); points[at].open(); }
    else if(e.key === 'Escape'){ hide(); }
  };
  box.onblur = hide;
}

function chartSection(span){
  var balance = S.anView === 'balance', list = monthsOf(span);
  var id = S.anAcct, all = units(), u = all.filter(function(x){ return x.id === id; })[0];
  var owed = !!u && u.kind !== 'bank';
  function view(v){ S.anView = v; render(); focusKey('view-' + v); }
  var sw = h('div.seg.kinds.views', {role:'radiogroup', 'aria-label':'What the chart shows'}, [['flow', 'In and out'], ['balance', 'Balance']].map(function(v){
    var on = (v[0] === 'balance') === balance;
    return h('button', {role:'radio', 'aria-checked':String(on), tabindex:on ? '0' : '-1', text:v[1], 'data-f':'view-' + v[0], onclick:function(){ view(v[0]); },
      onkeydown:function(e){ if(e.key === 'ArrowLeft' || e.key === 'ArrowRight'){ e.preventDefault(); e.stopPropagation(); view(v[0] === 'flow' ? 'balance' : 'flow'); } }});
  }));
  var pick = balance ? h('button.fchip', {'data-f':'an-acct', 'aria-haspopup':'dialog', 'aria-label':'Balance of ' + (u ? u.name : 'net') + '. Change', onclick:function(e){
    var rows = [{label:'Net balance', on:!id, run:function(){ S.anAcct = ''; render(); focusKey('an-acct'); }}].concat(all.map(function(x){
      return {label:x.name + (x.kind === 'loan' || x.kind === 'card' ? ', owed' : ''), on:x.id === id, run:function(){ S.anAcct = x.id; render(); focusKey('an-acct'); }};
    }));
    openChoices(e.currentTarget, 'Balance of', rows);
  }}, h('span', {text:u ? u.name + (owed ? ', owed' : '') : 'Net balance'}), icon('down')) : null;

  var say = null, keys = [], notes = [], series = null;
  function key(cls, text){ return h('span', null, h('i.' + cls, {'aria-hidden':'true'}), text); }
  if(balance){
    series = seriesOf(span, id);
    var known = series.filter(function(p){ return p.amount != null; });
    if(known.length){
      var last = known[known.length - 1], first = known[0], d = last.amount - first.amount;
      say = h('p.csay', null, h('b', {text:money(last.amount) + (owed ? ' owed' : '')}), ' on ' + dayText(last.day) + (Math.abs(d) < 100 ? ', about the same as on ' : ', ' + money(Math.abs(d)) + (d > 0 ? ' more than on ' : ' less than on ')) + dayText(first.day) + '.');
      keys = [key('kl' + (owed ? '.owed' : ''), u ? u.name : 'Net balance'), series.some(function(p){ return p.incomplete; }) ? key('kl.dash', 'Incomplete') : null];
      if(Math.min.apply(null, known.map(function(p){ return p.amount; })) > 0) notes.push('The scale does not start at zero.');
    } else say = h('p.csay', {text:'Nothing is known in this period.'});
  } else {
    var over = list.some(function(f){ return f.state !== 'none' && f.left < 0; });
    keys = [key('kl', 'Money in'), key('kl.out', 'Money out: spent and loans'), key('kf', 'Left over'), over ? key('kf.over', 'More out than in') : null,
      list.some(function(f){ return f.state === 'partly'; }) ? key('kl.dash', 'Part of a month') : null];
    notes.push('Under each month: left over.');
  }
  var gone = list.filter(function(f){ return f.state === 'none'; });
  if(gone.length) notes.push((gone.length > 1 ? monthName(gone[0].month) + ' to ' + monthName(gone[gone.length - 1].month) : monthFull(gone[0].month)) + ': no statements.');

  var live = h('p.sr', {'aria-live':'polite'}), under = touchy() ? h('div.under-chart', null, h('span.sub', {text:'Touch the chart to read ' + (balance ? 'a day' : 'a month')})) : null;
  var label = balance ? (u ? u.name : 'Net balance') + ' over time' : 'Money in and money out by month';
  var box = h('div.plotbox', {tabindex:'0', role:'group', 'data-f':'an-chart', 'aria-label':label + '. Arrow keys read it, Enter opens.'});
  var empty = balance && !series.some(function(p){ return p.amount != null; });
  box.redraw = function(){
    clear(box); box.onkeydown = null;
    var fresh = box.cloneNode(false); fresh.redraw = box.redraw;
    box.replaceWith(fresh); box = fresh;
    var made = balance ? balanceChart(box, span, series, owed) : inOutChart(box, list);
    box.appendChild(made.frame.svg);
    readable(box, made, under, live);
  };
  if(!empty) later.push(function(){ if(box.clientWidth) box.redraw(); });
  return h('section.apart.trend', {'aria-labelledby':'h-trend'},
    h('h2.sr', {id:'h-trend', text:label}),
    h('header.ph', null, sw, pick), say,
    h('p.keyline', null, keys),
    empty ? null : box, under, live,
    notes.length ? h('p.sub.cnote', {text:notes.join(' ')}) : null);
}
function touchy(){ return mode !== 'desk'; }

/* ---------- 4 and 5. categories and payees ---------- */
/* a category's months, on its own scale from nothing */
function spark(values, partly){
  var W = phone() ? 60 : 96, H = 28, max = Math.max.apply(null, values.concat([1])), n = values.length;
  var pts = values.map(function(v, i){ return {x:n > 1 ? 3 + (W - 6) * i / (n - 1) : W / 2, y:H - 4 - (H - 8) * Math.max(0, v) / max, dash:partly[i]}; });
  var svg = sv('svg', {viewBox:'0 0 ' + W + ' ' + H, width:W, height:H, class:'chart spark', 'aria-hidden':'true'});
  drawLine(svg, pts, 'ln');
  svg.appendChild(sv('circle', {cx:pts[n - 1].x, cy:pts[n - 1].y, r:3}));
  return svg;
}
function categorySection(span){
  var prior = spanBefore(span), now = flow(rowsIn(span.from, span.to)), then = prior && flow(rowsIn(prior.from, prior.to));
  var rows = rowsIn(span.from, span.to), list = monthsOf(span).filter(function(f){ return f.state !== 'none'; });
  var cats = Object.keys(now.by).concat(prior ? Object.keys(then.by).filter(function(c){ return !(c in now.by); }) : [])
    .map(function(c){ return {name:c, amt:now.by[c] || 0, change:prior ? (now.by[c] || 0) - (then.by[c] || 0) : null, n:rows.filter(function(t){ return hasCategory(t) && catOf(t) === c; }).length}; })
    .sort(function(a, b){ return b.amt - a.amt; });
  function diffText(d){ return d == null ? '' : Math.abs(d) < 500 ? 'about the same' : money(Math.abs(d)) + (d > 0 ? ' more' : ' less'); }
  return h('section.apart.cats' + (prior ? '' : '.alone'), {'aria-labelledby':'h-cat'},
    h('header.ph', null, h('h2', {id:'h-cat', text:'Categories'}), h('span.sub', {text:prior ? 'Change from before' : ''})),
    cats.map(function(r){
      var values = list.map(function(f){ return f.by[r.name] || 0; }), diff = diffText(r.change);
      var said = list.map(function(f, i){ return monthName(f.month) + ' ' + money(values[i]); }).join(', ');
      var b = h('button.crow', {'data-f':'acat-' + slug(r.name), 'aria-label':r.name + ', ' + money(r.amt) + (diff ? ', ' + diff : '') + ', ' + plural(r.n, 'payment') + '. ' + said + '. Show payments', onclick:function(){ showTx({cat:r.name, month:'', from:span.from, to:span.to}); }},
        catTile(r.name), h('b.cn', {text:r.name}), spark(values, list.map(function(f){ return f.state === 'partly'; })),
        h('span.ca', {text:money(r.amt)}), prior ? h('span.cd', {text:diff}) : null);
      return tint(b, r.name);
    }),
    cats.length ? h('div.ctotal', null, h('span', {text:'Spent'}), h('b', {text:money(now.spent)})) : h('p.sub', {text:'Nothing was spent.'}));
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
    h('div.surface.sheet', null, figureSection(span), chartSection(span), h('div.pair', null, categorySection(span), payeeSection(span))),
    everySection()));
}
function everySection(){
  var box = h('section.every', {id:'every', 'aria-labelledby':'h-every'},
    h('header.ph', null, h('h2', {id:'h-every', text:'Every month'}), h('span.sub', {text:'The last twelve months, whatever period is chosen above'})));
  monthly(box);
  return box;
}
