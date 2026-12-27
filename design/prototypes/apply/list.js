'use strict';
/* What a job says about itself, what can be done with it, and Add links. */
function money(n){ return '$' + n.toFixed(2); }
function ord(n){ return n + (n % 10 === 1 && n !== 11 ? 'st' : n % 10 === 2 && n !== 12 ? 'nd' : n % 10 === 3 && n !== 13 ? 'rd' : 'th'); }
function named(j){ return j.read || j.named; }
function replied(j){ return S.follow && j.kind === 'applied' && j.reply ? j.reply : null; }
function maybeMail(j){ return S.follow && j.kind === 'applied' && j.maybe ? j.maybe : null; }
function noReply(j){ return S.follow && j.kind === 'applied' && !j.reply && !j.maybe && j.day >= 30; }
function mark(j){ var r = replied(j); return r ? REPLIES[r.t] : KINDS[j.kind]; }
function stateName(j){ return mark(j).state; }
function stateEl(j){ var m = mark(j); return h('span.state.' + m.tone, {text:m.state}); }

/* the one line only this job could have */
function story(j){
  var r = replied(j);
  if(maybeMail(j)) return j.maybe.line;
  if(r) return r.line;
  if(noReply(j)) return 'No reply in ' + j.day + ' days';
  switch(j.kind){
    case 'applied':
      if(j.byWord) return 'Marked sent by you, no confirmation page seen';
      var said = '“' + (j.sent.words || '').replace(/\.$/, '') + '”';
      if(j.byMail) return 'Their mail says ' + said;
      return said + (j.sent.ref ? ' · ref ' + j.sent.ref : ' · no reference given');
    case 'questions': return 'Asks: “' + j.questions[0].q + '”' + (j.questions.length > 1 ? ' and ' + (j.questions.length - 1) + ' more' : '');
    case 'review': {
      var rows = [].concat.apply([], j.answers.map(function(g){ return g.rows; }));
      var own = rows.filter(function(x){ return x[2] === 'Worked out' || x[2] === 'Usual answer'; }).length;
      return 'Ready to send: ' + j.answers.length + ' pages, ' + rows.length + ' answers, ' + own + ' it chose itself';
    }
    case 'captcha': return 'Captcha on page 3, everything before it is filled';
    case 'code': return 'The site sent a code to s…@example.com at ' + hhmm(j.min);
    case 'unclear': return j.stoppedLate ? 'You stopped it just after Submit, so it may be sent' : 'Pressed Submit at ' + hhmm(j.min) + ', then the page went blank';
    case 'stuck': return 'Stuck on page 2: the start date box refused every value';
    case 'decision': return 'Asks: “' + j.questions[0].q + '”';
    case 'duplicate': { var o = find(j.same); return o ? 'Same job as ' + o.title + ', applied ' + shortDate(o.day) + ' through LinkedIn' : 'Same job as one you already applied to'; }
    case 'already': case 'limit': case 'closed': return '“' + j.quote + '”';
    case 'ruled': return '“' + j.quote + '”, ' + j.limitText;
    case 'trouble': return 'AI limit reached, tries again at ' + j.retryAt;
    case 'queued': {
      var i = queue().indexOf(j);
      return ord(i + 1) + ' in line' + (S.paused ? ', the queue is paused' : ', about ' + (i + 1) * 2 + ' min');
    }
    case 'ready': return 'Not started, added ' + (j.day === 0 ? 'today at ' + hhmm(j.min) : j.day === 1 ? 'yesterday' : shortDate(j.day)) + (j.review ? ' · Asks before sending' : '') + (j.resume !== 'Best match' ? ' · ' + j.resume + ' resume' : '');
    case 'stopped': return 'You stopped it on page ' + (j.stoppedPage || 1) + ', nothing sent';
    case 'running': return stepNow();
  }
}
function drawNow(){
  var bar = clear($('nowbar')), r = running();
  var show = r && S.view !== 'apply' && !(S.view === 'job' && S.job === r.id);
  bar.hidden = !show;
  $('device').classList.toggle('has-now', !!show);
  if(!show) return;
  add(bar, [h('button.nowopen', {'data-f':'now-open', onclick:openLive, 'aria-label':'Watch ' + fullLabel(r)},
      h('span.thumb', {'data-live':'art', html:pageArt(r, frame())}),
      h('span.txt', null, h('span.ti', {text:fullLabel(r)}), h('span.sub', {'data-live':'step', text:stepNow()}))),
    h('span.meta', {'data-live':'time', text:runTime()}),
    btn('Stop', stopJob, '', {'data-f':'now-stop'})]);
}

/* ---------- acts ---------- */
function startJobs(list){
  var back = snapshot(), was = running(), ids = list.map(function(j){ return j.id; });
  list.forEach(function(j){ moveTo(j, 'queued'); touch(j); delete S.picked[j.id]; });
  S.choosing = false;
  var began = !was && startNext();
  refresh();
  var n = list.length, msg = began ? (n === 1 ? 'Started.' : 'Started the first of ' + n + '.') : S.paused ? (n === 1 ? 'Queued. The queue is paused.' : n + ' queued. The queue is paused.') : (n === 1 ? 'Queued.' : n + ' jobs queued.');
  toast(msg, began ? null : function(){ back(); ids.forEach(function(id){ if(find(id).kind === 'ready') S.picked[id] = true; }); refresh(); });
}
function removeJob(j){
  var i = JOBS.indexOf(j);
  JOBS.splice(i, 1); delete S.picked[j.id];
  closeAll();
  if(S.view === 'job') S.view = 'apply';
  refresh();
  toast('Removed ' + cut(label(j), 40) + '.', function(){ JOBS.splice(i, 0, j); refresh(); });
}
/* the queue and Ready keep the order the user gave them */
function unstarted(){ return inStage('ready').filter(function(j){ return j.kind === 'ready'; }); }
function peers(j){ return j.kind === 'ready' ? unstarted() : queue(); }
function reorder(j, d){
  var l = peers(j), i = l.indexOf(j), k = i + d;
  if(k < 0 || k >= l.length) return;
  var a = JOBS.indexOf(j), b = JOBS.indexOf(l[k]);
  JOBS[a] = l[k]; JOBS[b] = j;
  var f = document.activeElement && document.activeElement.getAttribute('data-f');
  refresh();
  if(k === 0 && d < 0) focusKey('down-' + j.id); else if(k === l.length - 1 && d > 0) focusKey('up-' + j.id); else focusKey(f);
  $('say').textContent = 'Moved to position ' + (k + 1) + ' of ' + l.length;
}
function togglePause(){ S.paused = !S.paused; if(!S.paused && !running()) startNext(); refresh(); toast(S.paused ? 'Paused the queue.' : 'Resumed the queue.'); }

/* drag by the handle: the row moves among its siblings, the order is read back on release */
function dragGrip(j){
  var g = h('span.grip', {'aria-hidden':'true', title:'Drag to reorder'}, icon('grip'));
  g.addEventListener('pointerdown', function(e){
    var row = g.closest('[data-id]'), box = row.parentNode;
    e.preventDefault(); S.dragging = true; row.classList.add('dragged'); g.setPointerCapture(e.pointerId);
    function move(ev){
      var sibs = by('[data-id]', box).filter(function(x){ return x !== row; });
      var after = sibs.filter(function(x){ var r = x.getBoundingClientRect(); return ev.clientY > r.top + r.height / 2; }).pop();
      var ref = after ? after.nextSibling : sibs[0];
      if(ref !== row && row.nextSibling !== ref){ box.insertBefore(row, ref); g.setPointerCapture(e.pointerId); }
      var sc = $('scroll').getBoundingClientRect();
      if(ev.clientY > sc.bottom - 40) $('scroll').scrollTop += 12; else if(ev.clientY < sc.top + 40) $('scroll').scrollTop -= 12;
    }
    function end(){
      window.removeEventListener('pointermove', move); window.removeEventListener('pointerup', end); window.removeEventListener('pointercancel', end);
      var moved = by('[data-id]', box).map(function(x){ return find(x.getAttribute('data-id')); });
      var slots = []; JOBS.forEach(function(x, i){ if(moved.indexOf(x) >= 0) slots.push(i); });
      slots.forEach(function(s, i){ JOBS[s] = moved[i]; });
      S.dragging = false; refresh();
    }
    window.addEventListener('pointermove', move); window.addEventListener('pointerup', end); window.addEventListener('pointercancel', end);
  });
  return g;
}

function actName(j){ return replied(j) ? 'Open' : maybeMail(j) ? 'Check' : j.kind === 'unclear' && !S.follow ? 'Open' : KINDS[j.kind].act; }
/* opens the window with what is asked ready, to go through all that wait */
function doAct(j){
  openJob(j.id, true);
  if(j.kind === 'captcha') toast('Opened the page in your browser.');
}
function emptyFirst(){
  return h('div.first', null, h('h2', {text:'Paste links to jobs you want'}),
    h('p', {text:'Talaria opens each posting, fills the form from your profile and resume, and sends it. It asks only what it does not know.'}),
    h('ol', null, h('li', {text:'Add one link or many. They wait until you start them.'}), h('li', {text:'Start them all, or pick a few. One runs at a time.'}), h('li', {text:'Watch it work, or come back later to see what needs you.'})),
    btn('Add links', openAdd, '.primary', {'data-f':'add-first'}));
}
/* ---------- add links ---------- */
function norm(u){ return u.trim().replace(/\/+$/, ''); }
/* a line at a time: the links in it, or the whole line as not a link */
function parseLinks(text){
  var seen = {}, out = [];
  text.split(/\r?\n/).forEach(function(line){
    if(!line.trim()) return;
    var links = line.split(/\s+/).map(function(w){ return w.replace(/^[<("']+|[>)"',.;]+$/g, ''); }).filter(function(w){ return /^https?:\/\/[^\s\/]+\.[^\s\/]+/i.test(w); });
    if(!links.length){ out.push({text:line.trim(), kind:'bad'}); return; }
    links.forEach(function(word){
      var k = norm(word), old = JOBS.filter(function(j){ return norm(j.url) === k; })[0];
      out.push(old ? {text:word, kind:'old', job:old} : seen[k] ? {text:word, kind:'twice'} : {text:word, kind:'new'});
      seen[k] = true;
    });
  });
  return out;
}
function exampleLinks(){
  var old = JOBS.filter(function(j){ return j.kind === 'applied'; })[0];
  var n = 4500000 + Math.floor(Math.random() * 90000);
  return ['https://www.linkedin.example.com/jobs/view/' + n, 'https://boards.example.com/fourthcoffee/roles/' + (n % 9000 + 1000), old ? old.url : 'https://jobs.example.com/coho/9001', 'hello there'].join('\n');
}
function openAdd(){
  if(stack.length) closeAll();
  openLayer('modal add', 'Add links', function(l, again){
    if(again) return;
    var d = S.drafts.add || (S.drafts.add = {text:'', when:'wait'});
    var list = h('ul.parsed', {'aria-live':'polite'}), go_;
    function update(){
      d.text = ta.value;
      var p = parseLinks(d.text), fresh = p.filter(function(x){ return x.kind === 'new'; }).length;
      add(clear(list), p.map(function(x){
        return h('li', null, h('span.badge.' + x.kind, {text:x.kind === 'new' ? 'New' : x.kind === 'bad' ? 'Not a link' : 'Already here'}),
          h('span.purl', null, h('span.u', {text:x.text.replace(/^https?:\/\/(www\.)?/, '')}),
            x.kind === 'old' && h('button.link', {text:'Same as ' + fullLabel(x.job) + ', ' + stateName(x.job).toLowerCase(), onclick:function(){ closeLayer(l); openJob(x.job.id); }}),
            x.kind === 'twice' && h('span.sub', {text:'Pasted twice. It is added once.'})));
      }));
      go_.disabled = !fresh;
      go_.textContent = !fresh ? 'Add links' : (d.when === 'now' ? 'Add and start ' : 'Add ') + fresh + (fresh === 1 ? ' link' : ' links');
    }
    var ta = h('textarea.field', {id:'links', rows:'5', 'data-first':true, 'data-f':'links', placeholder:'Paste links to job postings, one or many', oninput:update});
    ta.value = d.text;
    function radio(v, title, sub){
      return h('label.radio', null, h('input', {type:'radio', name:'when', value:v, checked:d.when === v, onchange:function(){ d.when = v; update(); }}), h('span', null, h('b', {text:title}), h('small', {text:sub})));
    }
    go_ = btn('Add links', function(){
      var fresh = parseLinks(ta.value).filter(function(x){ return x.kind === 'new'; }); if(!fresh.length) return;
      var made = fresh.map(function(x){
        var u = x.text.replace(/^https?:\/\//, ''), i = u.indexOf('/');
        var cos = ['Fourth Coffee','Lamna Healthcare','Wingtip','Coho Winery'], ts = ['Software Engineer','Frontend Engineer','Product Engineer'];
        var j = makeJob({url:x.text, host:i < 0 ? u : u.slice(0, i), path:i < 0 ? '/' : u.slice(i), kind:'ready', company:cos[SEQ % 4], title:ts[SEQ % 3], outcome:'applied', id:'n' + (SEQ + 1), added:1000 + SEQ});
        touch(j); return j;
      });
      made.forEach(function(j){ JOBS.push(j); });
      S.drafts.add = null; closeLayer(l);
      clearFilters();
      if(S.view !== 'apply') S.view = 'apply';
      if(d.when === 'now'){ startJobs(made); return; }
      S.fold.ready = false; refresh();
      var first = document.querySelector('[data-id="' + made[0].id + '"]'); if(first) first.scrollIntoView({block:'center'});
      toast(made.length === 1 ? 'Added 1 link to Ready.' : 'Added ' + made.length + ' links to Ready.', function(){ made.forEach(function(j){ var i = JOBS.indexOf(j); if(i >= 0 && j.kind === 'ready') JOBS.splice(i, 1); }); refresh(); });
    }, '.primary', {'data-main':true, 'data-f':'add-go'});
    var grab = h('div.grab', {'aria-hidden':'true'}), hd = h('header.mh', null, tile('apply'), h('b', {text:'Auto Apply'}), h('span.pos'), ibtn('Close', 'close', function(){ closeLayer(l); }));
    add(clear(l.node), [grab, hd, h('div.mbody', null, h('div.mc', null, h('h2', {text:'Add links'}),
      h('div', null, h('label.label', {for:'links', text:'Links'}), ta),
      list,
      h('fieldset.radios', null, h('legend.label', {text:'Then'}), radio('wait', 'Wait in Ready', 'Nothing is opened until you start it.'), radio('now', 'Start now', 'They join the queue straight away.')))),
      h('footer.mf', null, go_, btn('Cancel', function(){ closeLayer(l); }))]);
    sheetSwipe(l, [grab, hd]);
    l.fill = function(text){ ta.value = text; update(); ta.focus({preventScroll:true}); };
    update();
    ta.focus({preventScroll:true});
  });
}
function putExamples(){
  var top = stack[stack.length - 1];
  if(!top || !top.fill){ openAdd(); top = stack[stack.length - 1]; }
  top.fill(exampleLinks());
}
