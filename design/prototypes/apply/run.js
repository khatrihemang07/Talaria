'use strict';
/* The running job plays by itself. Never more than one. */
var RUN = null;
function mmss(s){ s = Math.floor(s); return Math.floor(s / 60) + ':' + ('0' + s % 60).slice(-2); }
function script(j){
  var res = resumeFile(j), A = ANSWERS(j);
  function a(p, from, to){ return {page:p, rows:A[p].rows.slice(from, to)}; }
  function says(say, o){ return Object.assign({say:say}, o); }
  var open = [[0,'Opening the posting',{page:'blank'}, says('Opening the posting')], [3,'Reading the posting',{page:'board'}, says('Reading the posting')], [6,'Read the posting: title, place and 4 requirements',{page:'board'}], [9,'Pressed Apply on the posting',{page:'board', press:true}, says('Read the posting, now going to the company’s site')], [11,'Moved to the company’s site',{page:'company'}]];
  if(j.outcome === 'closed') return open.concat([[15,'Read the company’s page',{page:'closed'}], [20,'Left the form unopened',{page:'closed'}, says('The role is closed, so I filled nothing', {end:'closed'})]]);
  if(j.outcome === 'send') return [[0,'Opening the form again',{page:'blank'}, says('Opening the form again, to send it')], [2,'Filled your details and uploaded your resume',{page:'form1', fill:5, upload:true}, a(0,0,6)], [3,'Filled your experience',{page:'form2', fill:4}, a(1,0,4)], [4,'Filled the questions',{page:'form3', fill:4}, a(2,0,3)], [7,'Pressed Submit application',{page:'form3', fill:4, press:true}, says('Filled it again with the same answers, now pressing Submit', {final:true})], [10,'Waiting for the confirmation',{page:'spinner'}, says('Pressed Submit, waiting for their confirmation')], [13,'Saw the confirmation',{page:'confirm'}, says('They confirmed it, the application is sent', {end:'applied'})]];
  var lead = j.outcome === 'code' ? [[0,'Opening the form again',{page:'blank'}, says('Opening the form again, with your code')], [3,'Entered the code from your mail',{page:'codepage', reply:true, press:true}]] : open.concat([[14,'Read the company’s version of the description',{page:'company'}, says('Read the company’s own version, now opening their form')], [16,'Pressed Apply for this job',{page:'company', press:true}]]);
  var t = j.outcome === 'code' ? -11 : 0;
  function S_(at, text, frame, o){ return [at + t, text, frame, o]; }
  var rest = [
    S_(18,'Opened page 1 of 3',{page:'form1', fill:0}, says('Opened their form, now filling your details')),
    S_(20,'Filled First name',{page:'form1', fill:1}, a(0,0,1)),
    S_(21,'Filled Last name',{page:'form1', fill:2}, a(0,2,3)),
    S_(23,'Filled Email and Phone',{page:'form1', fill:4}, {page:0, rows:[A[0].rows[1], A[0].rows[3]]}),
    S_(25,'Filled City',{page:'form1', fill:5}, a(0,4,5)),
    S_(27,'Uploaded your resume ' + res,{page:'form1', fill:5, upload:true}, a(0,5,6)),
    S_(29,'Opened page 2 of 3',{page:'form2', fill:0}, says('Uploaded the resume, now filling Experience')),
    S_(31,'Filled Current company and Years of experience',{page:'form2', fill:2}, a(1,0,2)),
    S_(34,'Chose Notice period',{page:'form2', fill:3}, a(1,2,3)),
    S_(36,'Answered the work permit question',{page:'form2', fill:4}, a(1,3,4)),
    S_(38,'Opened page 3 of 3',{page:'form3', fill:0}, says('Filled your experience, now writing the answers')),
    S_(41,'Wrote “Why ' + j.company + '?”',{page:'form3', fill:1}, a(2,0,1))];
  if(j.outcome === 'question') return lead.concat(rest, [S_(45,'Left Expected salary empty',{page:'question', fill:1}, says('Your profile has no expected salary, so I stopped to ask you', {end:'questions'}))]);
  return lead.concat(rest, [
    S_(43,'Filled Expected salary and How did you hear about us?',{page:'form3', fill:3}, a(2,1,3)),
    S_(45,'Ticked “The details above are correct”',{page:'form3', fill:4}),
    S_(47,'Pressed Submit application',{page:'form3', fill:4, press:true}, says('Everything is filled, now pressing Submit', {final:true})),
    S_(50,'Waiting for the confirmation',{page:'spinner'}, says('Pressed Submit, waiting for their confirmation')),
    S_(53,'Saw the confirmation',{page:'confirm'}, says('They confirmed it, the application is sent', {end:'applied'}))]);
}
function startNext(quiet){
  if(RUN || S.paused) return false;
  var j = queue()[0]; if(!j) return false;
  j.kind = 'running'; touch(j);
  RUN = {job:j, steps:script(j), i:0, t:0, last:performance.now()};
  j.timeline.push([j.at, 'Started applying']);
  /* the first job is shown a few seconds in, so the card has something to say */
  if(quiet && RUN.steps.length > 6) RUN.t = 6.2, RUN.i = 2, read(j);
  return true;
}
function stopRun(){ RUN = null; S.last = null; }
function cur(){ return RUN.steps[RUN.i]; }
/* the agent's latest sentence */
function stepNow(){
  if(!RUN) return '';
  for(var i = RUN.i; i >= 0; i--){ var o = RUN.steps[i][3]; if(o && o.say) return o.say; }
  return cur()[1];
}
function runTime(){ return RUN ? mmss(RUN.t) : ''; }
function runCost(){ return RUN ? '$' + (0.01 + Math.min(RUN.t, 60) * 0.0041).toFixed(2) : ''; }
function frame(){
  if(!RUN) return {page:'blank'};
  var f = Object.assign({}, cur()[2]); if(RUN.notice) f.notice = RUN.notice; return f;
}
function pageNo(){ if(!RUN) return ''; var m = cur()[2].page.match(/form(\d)/); return m ? m[1] + ' of 3' : cur()[2].page === 'question' ? '3 of 3' : ''; }
/* what was filled, with a notice period you sent by message */
function rowsOf(o){
  if(!o || !o.rows) return null;
  return RUN.notice ? o.rows.map(function(r){ return r[0] === 'Notice period' ? [r[0], RUN.notice, 'You'] : r; }) : o.rows;
}
function actsSoFar(){ return RUN ? RUN.steps.slice(0, RUN.i + 1).map(function(s){ return [s[0], s[1], rowsOf(s[3])]; }) : []; }
function liveAnswers(){
  if(!RUN) return [];
  var names = ['Your details','Experience','Questions'], pages = [];
  RUN.steps.slice(0, RUN.i + 1).forEach(function(s){ var o = s[3]; if(o && o.rows) pages[o.page] = (pages[o.page] || []).concat(rowsOf(o)); });
  return pages.map(function(rows, i){ return {page:names[i], rows:rows}; }).filter(Boolean);
}
/* does: [the action, the agent's sentence, what it says in the messages once done] */
function heard(text, does){
  if(!RUN) return;
  var m = text.match(/notice.*?(\d+\s*(days?|months?|weeks?))/i);
  if(m) RUN.notice = m[1];
  var next = RUN.steps[RUN.i + 1], at = next ? Math.min(next[0], RUN.t + 1) : RUN.t + 1;
  var f = cur()[2];
  RUN.steps.splice(RUN.i + 1, 0, [at, 'Read your message: “' + cut(text, 60) + '”', f, {say:'Read your message, carrying on with it in mind'}]);
  if(does) RUN.steps.splice(RUN.i + 2, 0, [at + 1.5, does[0], Object.assign({}, f, {press:true}), {say:does[1], tell:does[2]}]);
  for(var k = RUN.i + (does ? 3 : 2); k < RUN.steps.length; k++) RUN.steps[k] = [Math.max(RUN.steps[k][0], at + (k - RUN.i - 1) * 1.5), RUN.steps[k][1], RUN.steps[k][2], RUN.steps[k][3]];
}
function holdBeforeSubmit(){
  if(!RUN) return;
  RUN.job.review = true;
  var i = RUN.steps.map(function(s){ return !!(s[3] && s[3].final); }).indexOf(true);
  if(i > RUN.i) RUN.steps.splice(i, RUN.steps.length - i, [RUN.steps[i][0], 'Left Submit unpressed', {page:'form3', fill:4}, {say:'Everything is filled. You asked to see it, so I did not press Submit', end:'review'}]);
}
function record(j, result, tone){
  var names = {board:'Posting', company:'Company site', closed:'Company site', codepage:'Code', form1:'Page 1', form2:'Page 2', form3:'Page 3', question:'Page 3', spinner:'Page 3', confirm:'Confirmation'};
  var pages = [], waiting = [];
  RUN.steps.slice(0, RUN.i + 1).forEach(function(s){
    var f = Object.assign({}, s[2]); if(RUN.notice) f.notice = RUN.notice;
    var name = names[f.page], step = [s[0], s[1], rowsOf(s[3])], say = s[3] && s[3].say;
    if(!name){ waiting.push(step); return; }
    var p = pages[pages.length - 1];
    if(!p || p.name !== name){ p = {name:name, forms:/^Page|^Code/.test(name), before:{page:f.page === 'codepage' ? 'codepage' : /^Page/.test(name) ? 'form' + name.slice(5) : f.page, fill:0}, after:f, steps:waiting}; pages.push(p); waiting = []; }
    p.after = f; p.steps.push(step); if(say) p.say = say;
  });
  if(!pages.length) pages = [{name:'Posting', before:{page:'blank'}, after:{page:'blank'}, steps:waiting}];
  j.attempts.push({day:0, sec:Math.max(1, Math.round(RUN.t)), usd:Number(runCost().slice(1)), start:'Today, ' + clock(), dur:durText(RUN.t), cost:runCost(), result:result, tone:tone, pages:pages});
}
function finish(end){
  var j = RUN.job, ans = liveAnswers();
  if(ans.length) j.answers = ans;
  if(!j.read){ var n = JOBS.indexOf(j); read(j); }
  NOW += 2;
  var R = {applied:['applied','Applied','ok','Sent, and the confirmation was seen'], questions:['questions','Stopped to ask you 1 question','wait','Stopped to ask you about salary'], closed:['closed','Closed before anything was filled','wait','Found closed'], review:['review','Filled, waiting for you','wait','Filled, waiting for you']}[end];
  record(j, R[1], R[2]);
  moveTo(j, R[0]); touch(j); j.timeline.push([j.at, R[3]]);
  if(end === 'applied'){ j.sent = sentFor(j); j.byWord = j.byMail = false; j.told = j.told && j.told.length ? j.told : told(); j.answers = j.answers || ANSWERS(j); }
  if(end === 'questions'){ j.questions = [{q:'What salary do you expect?', key:'Expected salary', options:['16 lakh a year','18 lakh a year','20 lakh a year'], saved:'your profile'}]; }
  if(end === 'closed') j.quote = 'This role is no longer accepting applications.';
  S.last = j; RUN = null;
  var msg = {applied:'Applied: ', questions:'Needs an answer: ', closed:'Closed: ', review:'Ready to send: '}[end] + j.title + ' at ' + cut(j.company, 28) + '.';
  toast(msg);
  S.nextAt = performance.now() + 1500 / S.speed;
}
function stopJob(){
  if(!RUN) return;
  var page = Number(pageNo().charAt(0)) || 1;
  var j = RUN.job, late = RUN.steps.slice(0, RUN.i + 1).some(function(s){ return s[3] && s[3].final; });
  var ans = liveAnswers(); if(ans.length) j.answers = ans;
  if(!j.read) read(j);
  RUN.steps.splice(RUN.i + 1, 0, [RUN.t, 'You pressed Stop', cur()[2], {say:late ? 'You stopped me after the last click, so it may have been sent' : 'You stopped me, so nothing was sent'}]);
  RUN.i++;
  record(j, late ? 'Stopped after the last click' : 'You stopped it before sending', late ? 'bad' : 'wait');
  moveTo(j, late ? 'unclear' : 'stopped'); touch(j); j.stoppedLate = late; j.stoppedPage = page; j.timeline.push([j.at, late ? 'You stopped it after the last click' : 'You stopped it']);
  S.last = j; RUN = null; S.nextAt = performance.now() + 2500 / S.speed;
  refresh();
  toast(late ? 'Stopped. It may have been sent, so it will not be sent again by itself.' : 'Stopped. Nothing was sent, and the job is kept.');
}
function tick(){
  var now = performance.now();
  if(!RUN){
    if(S.nextAt && now >= S.nextAt){ S.nextAt = 0; if(startNext()) refresh(); }
    return;
  }
  var dt = Math.min(1, (now - RUN.last) / 1000) * S.speed; RUN.last = now; RUN.t += dt;
  var moved = false, told_ = false;
  while(RUN.i < RUN.steps.length - 1 && RUN.t >= RUN.steps[RUN.i + 1][0]){
    RUN.i++; moved = true;
    if(cur()[3] && cur()[3].tell){ RUN.job.messages.push({who:'agent', text:cur()[3].tell, at:clock(), ts:NOW}); told_ = true; }
    if(cur()[3] && cur()[3].end){ RUN.t = cur()[0]; finish(cur()[3].end); refresh(); return; }
  }
  /* the posting has been read: the job gets its title and company */
  if(moved && !RUN.job.read && /^Read the posting/.test(cur()[1])){ read(RUN.job); refresh(); return; }
  /* a new message redraws whatever shows it */
  if(told_){ refresh(); return; }
  by('[data-live="time"]').forEach(function(e){ e.textContent = runTime(); });
  by('[data-live="cost"]').forEach(function(e){ e.textContent = runCost(); });
  if(!moved) return;
  /* the open live view takes each step; the table behind it only changes its own words */
  redrawLive();
  if(S.view === 'job' && S.job === RUN.job.id && S.section === 'attempts'){ refresh(); return; }
  var art = pageArt(RUN.job, frame());
  by('[data-live="art"]').forEach(function(e){ e.innerHTML = art; });
  by('[data-live="step"]').forEach(function(e){ e.textContent = stepNow(); });
  by('[data-live="page"]').forEach(function(e){ e.textContent = pageNo() || 'Posting'; });
}
function runOne(){
  closeAll();
  if(running()){ openLive(); toast('A job is already running. Only one runs at a time.'); return; }
  if(S.data === 'none' && !JOBS.length) JOBS = [];
  S.paused = false; S.nextAt = 0;
  if(!queue().length){
    var r = inStage('ready').filter(function(x){ return x.kind === 'ready'; })[0];
    if(r) moveTo(r, 'queued');
    else {
      var n = 4600000 + SEQ;
      var j = makeJob({company:'Fourth Coffee', title:'Frontend Engineer', kind:'queued', outcome:'applied', host:'www.linkedin.example.com', path:'/jobs/view/' + n, id:'n' + (SEQ + 1)});
      j.added = 1000 + SEQ; touch(j); JOBS.unshift(j);
    }
  }
  startNext();
  if(S.view === 'job') S.view = 'apply';
  refresh(); $('scroll').scrollTop = 0; toast('Started a job.');
}
