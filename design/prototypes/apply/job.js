'use strict';
/* One job: the dialog, the full page, the live view and the messages. */
var LEVEL = {met:['check','Met'], partly:['part','Partly'], missing:['alert','Missing']};
function dl(rows){ return h('dl.dl', null, rows.filter(function(r){ return r && r[1]; }).map(function(r){ return [h('dt', {text:r[0]}), h('dd', null, r[1])]; })); }
function otherJobs(j){ return JOBS.filter(function(x){ return x !== j && (x.read || x.named) && x.company === j.company; }).length; }
function fitCount(j){ var c = {met:0, partly:0, missing:0}; j.fit.forEach(function(f){ c[f.level]++; }); return c; }
function fitList(rows){
  return h('ul.fit', null, rows.map(function(f){ return h('li.' + f.level, null, icon(LEVEL[f.level][0]), h('span', null, h('b', {text:LEVEL[f.level][1] + ': '}), f.req, h('small', {text:f.why}))); }));
}
function shot(j, o, cap, short){
  return h('figure.shot', null, h('button', {'aria-label':'Enlarge the picture: ' + cap, 'data-f':'shot-' + slug(cap), onclick:function(){ enlarge(j, o, cap); }, html:pageArt(j, o)}), h('figcaption', {text:short || cap}));
}
function enlarge(j, o, cap){
  openLayer('modal wide', cap, function(l){
    add(clear(l.node), [h('header.mh', null, tile('apply'), h('b', {text:cap}), h('span.pos'), ibtn('Close', 'close', function(){ closeLayer(l); })),
      h('div.mbody', null, h('div.big', {html:pageArt(j, o)}))]);
  }).node.focus();
}

/* ---------- where it stands ---------- */
function stands(j){
  var r = replied(j);
  if(r) return [REPLIES[r.t].state, {received:'They wrote to say it arrived.', asks:'It waits under Needs you until you press Done.', interview:'They asked to talk. The mail has the details.', rejected:'They wrote to say no.'}[r.t]];
  switch(j.kind){
    case 'ready': return ['Waiting for you to start it', 'Nothing has been opened or read yet.'];
    case 'queued': return ['In the queue', 'One job runs at a time.'];
    case 'running': return ['Applying now', ''];
    case 'questions': return ['It needs ' + j.questions.length + (j.questions.length === 1 ? ' answer' : ' answers'), 'Your profile does not say. Nothing has been sent.'];
    case 'review': return ['Filled in, waiting for you', 'You asked to see it before it is sent. Nothing has been sent.'];
    case 'captcha': return ['The site wants a captcha', 'Solve it on the open page, then press Continue. Nothing has been sent.'];
    case 'unclear': return ['Did it go through?', 'It will not be sent again by itself.'];
    case 'stuck': return ['It got stuck', 'Nothing was sent.'];
    case 'decision': return ['It needs your choice', 'Nothing was filled or sent.'];
    case 'code': return ['The site mailed you a code', 'Type it here, or let Mail find it. Nothing has been sent.'];
    case 'trouble': return ['Waiting to try again', 'Nothing was sent. It goes on by itself.'];
    case 'stopped': return ['You stopped it', 'The job and what was filled are kept.'];
    case 'applied': return j.byWord ? ['Marked applied', 'On your word. Talaria saw no confirmation page.'] : j.byMail ? ['Applied', 'Confirmed by a mail from ' + j.company + '.'] : ['Applied', 'Sent ' + (j.day === 0 ? 'today at ' + j.at : j.day === 1 ? 'yesterday' : 'on ' + j.at) + ', and the confirmation was seen.'];
    case 'duplicate': return ['Already sent once', 'Nothing was filled or sent this time.'];
    case 'already': return ['Already applied', 'The site says so. Nothing was sent this time.'];
    case 'limit': return ['The company limits applications', 'Nothing was sent.'];
    case 'closed': return ['The job is closed', 'Nothing was filled or sent.'];
    case 'ruled': return ['The posting rules you out', 'Nothing was filled or sent.'];
  }
}
/* where it stands: the state, the same line the row has, and what that means */
function standsEl(j, cls){
  var s = stands(j), m = mark(j);
  return h('div.stands' + (cls || '') + (m.tone === 'bad' ? '.bad' : ''), null, h('b', {text:s[0]}), h('p.story', {'data-live':j.kind === 'running' ? 'step' : null, text:story(j)}), s[1] && h('p.sub', {text:s[1]}));
}
function stateBody(j, where){
  var out = [], mb = maybeMail(j);
  if(mb) out.push(h('div.maybe', null, h('b', {text:'Probably about this job'}), mailRowOf(mb.mail), h('p.sub', {text:mb.why}),
    h('div.actions', null, btn('Yes', function(){ placeMail(j); }, '', {'data-f':'maybe-yes' + where}), btn('Another job', function(){ anotherJob(j); }, '.plain', {'data-f':'maybe-other' + where}))));
  if(j.kind === 'questions' || j.kind === 'decision') out.push(h('div.form', null, j.questions.map(function(q, i){
    var key = j.id + '-q' + i + where, val = S.drafts[j.id + '-q' + i] || '';
    function set(v){ S.drafts[j.id + '-q' + i] = v; }
    return h('fieldset.q', null, h('legend', {text:q.q}),
      h('div.chips', null, q.options.map(function(o){ return h('button.chip', {'aria-pressed':String(val === o), 'data-f':key + slug(o), onclick:function(){ set(o); refresh(); }}, val === o && icon('check'), o); })),
      h('input.field', {value:q.options.indexOf(val) >= 0 ? '' : val, placeholder:'Or type another answer', 'aria-label':q.q, 'data-f':key, oninput:function(e){ set(e.target.value); by('.chip', e.target.parentNode).forEach(function(c){ c.setAttribute('aria-pressed','false'); var s = c.querySelector('span'); if(s) s.remove(); }); }}),
      h('small.sub', {text:q.saved === 'this job only' ? 'Used for this job only.' : 'Saved to ' + q.saved + ', so it is asked once.'}));
  }), h('div.err', {role:'alert'})));
  if(j.kind === 'code') out.push(h('div', null, h('label.label', {for:'code' + where, text:'Code from the mail'}),
    h('input.field.code', {id:'code' + where, inputmode:'numeric', autocomplete:'one-time-code', placeholder:'6 digits', value:S.drafts[j.id + '-code'] || '', 'data-f':'code' + where, oninput:function(e){ S.drafts[j.id + '-code'] = e.target.value; }}),
    h('div.err', {role:'alert'})));
  if(j.kind === 'ready' && where === 'p') out.push(h('div.group', null,
    h('div.set', null, h('span.l', null, h('b', {text:'Review before sending'}), h('small', {text:'The form is filled, then waits for you.'})),
      h('button.switch', {role:'switch', 'aria-checked':String(j.review), 'aria-label':'Review before sending', 'data-f':'review' + where, onclick:function(){ j.review = !j.review; refresh(); }})),
    h('div.set', null, h('span.l', null, h('b', {text:'Resume'})), h('select.field', {'aria-label':'Resume', 'data-f':'resume' + where, onchange:function(e){ j.resume = e.target.value; refresh(); }},
      RESUMES.map(function(r){ var o = h('option', {value:r, text:r}); if(r === j.resume) o.selected = true; return o; })))));
  return out;
}
/* a mail from the job's company: who, what, when and the sentence that mattered */
function opensInMail(m){ toast('Opens in Mail: “' + m.subject + '”'); }
function mailRowOf(m){
  return h('button.mailrow', {'data-f':'jm-' + m.id, onclick:function(){ opensInMail(m); }},
    h('span.who', null, h('b', {text:m.from}), h('span.quiet2', {text:m.at})), h('span.subj', {text:m.subject}), h('span.quote', {text:'“' + m.line + '”'}));
}
/* newest first */
function mailsOf(j){ return S.follow && j.mails ? j.mails.slice().sort(function(a, b){ return b.ts - a.ts; }) : []; }
function notFollowed(j){
  if(S.follow || !/^(applied|unclear)$/.test(j.kind)) return null;
  return h('p.sub.nofollow', null, 'Replies in Mail are not followed. ', h('button.link', {text:'Settings', 'data-f':'to-settings', onclick:openSettings}));
}
/* the window shows the newest two */
function mailsBlock(j){
  if(S.mix !== 'apart') return notFollowed(j);
  var list = mailsOf(j);
  if(!list.length) return notFollowed(j);
  return h('div.block', null, h('h3', {text:'Mails'}), h('div.mails', null, list.slice(0, 2).map(mailRowOf)),
    list.length > 2 && h('button.link.earlier', {text:'All ' + list.length + ' mails', onclick:function(){ go('job', j.id); }}));
}
/* the user says which job a mail is about, and only then does its state change */
function placeMail(j, to){
  to = to || j;
  var was = j.maybe, wasReply = to.reply, wasMails = to.mails;
  delete j.maybe;
  to.mails = [was.mail].concat(to.mails || []);
  to.reply = was.reply;
  refresh();
  toast('Placed with ' + to.title + '. It reads ' + REPLIES[was.reply.t].state + '.', function(){ to.reply = wasReply; to.mails = wasMails; j.maybe = was; refresh(); });
}
function anotherJob(j){
  menuBox('Which job is it about?', JOBS.filter(function(x){ return x !== j && x.kind === 'applied' && x.company === j.company; }).map(function(x){
    return [x.title + ', applied ' + shortDate(x.day), 'apply', function(){ placeMail(j, x); }];
  }).concat([['None of these', 'close', function(){ var was = j.maybe; delete j.maybe; refresh(); toast('Left the mail alone.', function(){ j.maybe = was; refresh(); }); }]]));
}
/* [main, others, quiet]; each entry is a button. The window leaves the quiet ones to the full page. */
function stateActions(j){
  function again(msg){ moveTo(j, 'queued', true); touch(j); j.timeline.push([j.at, msg]); if(!running()) startNext(); refresh(); toast(running() === j ? 'Started again.' : S.paused ? 'First in the queue. The queue is paused.' : 'First in the queue.'); }
  var main = null, others = [], quiet = [];
  function m(t, f){ main = btn(t, f, '.primary', {'data-main':true, 'data-f':'main-act'}); }
  function o(t, f, c){ (/^(Remove|Copy link|Open the posting|Move back to Ready)$/.test(t) ? quiet : others).push(btn(t, f, c || '.plain')); }
  if(j.kind === 'ready'){ m('Start now', function(){ startJobs([j]); }); o('Remove', function(){ removeJob(j); }); }
  else if(j.kind === 'queued'){
    if(queue().indexOf(j) > 0) m('Run next', function(){ moveTo(j, 'queued', true); refresh(); toast('First in the queue.'); });
    else if(S.paused) m('Resume queue', togglePause);
    o('Move back to Ready', function(){ var b = snapshot(); moveTo(j, 'ready'); refresh(); toast('Back in Ready.', b); });
    o('Remove', function(){ removeJob(j); });
  } else if(j.kind === 'running'){ m('Watch it', function(){ closeAll(); openLive(); }); o('Stop', stopJob, ''); }
  else if(replied(j) && j.reply.t === 'asks'){
    m('Done', function(){ var was = j.reply; j.reply = {t:'received', line:'Done by you: ' + was.line}; refresh(); toast('Marked done.', function(){ j.reply = was; refresh(); }); });
    o('Open the mail', function(){ opensInMail(mailsOf(j)[0]); }, '');
  } else if(replied(j) && j.reply.t === 'interview'){ m('Open the mail', function(){ opensInMail(mailsOf(j)[0]); }); }
  else if(j.kind === 'captcha'){ m('Continue', function(){ j.outcome = 'send'; again('You solved the captcha'); }); o('Open the page', function(){ toast('Opened the page in your browser.'); }); }
  else if(j.kind === 'trouble'){ m('Try now', function(){ j.outcome = 'applied'; again('You asked it to try now'); }); o('Remove', function(){ removeJob(j); }); }
  else if(j.kind === 'duplicate'){ o('Open the other job', function(){ closeAll(); openJob(j.same); }, ''); o('Remove', function(){ removeJob(j); }); }
  else if(j.kind === 'already' || j.kind === 'limit'){ o('Remove', function(){ removeJob(j); }); }
  else if(j.kind === 'questions' || j.kind === 'decision') m(j.kind === 'decision' ? 'Send choice' : 'Send answers', function(){
    var miss = j.questions.filter(function(q, i){ return !(S.drafts[j.id + '-q' + i] || '').trim(); });
    if(miss.length){ by('.form .err').forEach(function(e){ e.textContent = 'Answer: ' + miss[0].q; }); return; }
    j.told = (j.told || []).concat(j.questions.map(function(q, i){ return [q.key, S.drafts[j.id + '-q' + i]]; }));
    j.outcome = 'applied'; again('You answered ' + j.questions.length + (j.questions.length === 1 ? ' question' : ' questions'));
  });
  else if(j.kind === 'review'){ m('Send application', function(){ j.outcome = 'send'; again('You approved it to be sent'); }); o('See the answers', function(){ go('job', j.id, 'attempts'); }); }
  else if(j.kind === 'unclear'){
    if(S.follow){ m('Check Mail for it', function(){ say(j, 'I got the mail, check it'); }); o('Mark it sent', function(){ say(j, 'Mark it sent'); }, ''); }
    else m('Mark it sent', function(){ say(j, 'Mark it sent'); });
    o('Try again', function(){ confirmBox('Apply again?', j.company + ' may then get your application twice.', 'Apply again', function(){ j.outcome = 'applied'; again('You chose to apply again'); }); });
  } else if(j.kind === 'stuck'){ m('Try again', function(){ j.outcome = 'applied'; again('You asked it to try again'); }); o('Remove', function(){ removeJob(j); }); }
  else if(j.kind === 'code'){
    m('Enter code', function(){
      if(!/^\s*\d{3}\s?\d{3}\s*$/.test(S.drafts[j.id + '-code'] || '')){ by('.code + .err').forEach(function(e){ e.textContent = 'Type the 6 digits from the mail.'; }); return; }
      j.outcome = 'code'; again('You typed the code');
    });
    o('Look in Mail for it', function(){ say(j, 'Find the code in my mail'); }, '');
  } else if(j.kind === 'stopped'){ m('Start again', function(){ j.outcome = 'applied'; again('You started it again'); }); o('Remove', function(){ removeJob(j); }); }
  else if(j.kind === 'ruled'){ m('Apply anyway', function(){ j.outcome = 'applied'; again('You chose to apply anyway'); }); o('Remove', function(){ removeJob(j); }); }
  else if(j.kind === 'closed'){ o('Remove', function(){ removeJob(j); }, ''); }
  if(/applied|closed|ruled|already|limit/.test(j.kind)) o('Open the posting', function(){ toast('Opened the posting in your browser.'); });
  if(j.read || j.url) o('Copy link', function(){ if(navigator.clipboard) navigator.clipboard.writeText(j.url).catch(function(){}); toast('Link copied.'); });
  return [main, others, quiet];
}
function keyFacts(j){
  if(!j.read) return dl([['Site', j.host.replace('www.','')], ['Link', h('span.url', {text:j.path})], ['Added', j.at]]);
  var f = j.facts;
  return dl([['Pay', f.pay], ['Experience', f.exp], ['Place', f.place + (f.office ? ', ' + f.office : f.mode ? ', ' + f.mode.toLowerCase() : '')], ['Closes', f.closes], j.sent && ['Reference', j.sent.ref], j.sent && ['Resume sent', j.sent.resume]]);
}
/* ---------- messages ---------- */
function suggestions(j){
  var link = 'The apply link is here, just click it';
  if(j.ask) return ['Yes', 'No'];
  if(j.kind === 'stuck') return [link, 'What went wrong?'];
  if(j.kind === 'unclear') return S.follow ? ['I got the mail, check it', 'Mark it sent'] : ['Mark it sent'];
  if(j.kind === 'running') return [link, 'My notice period is 15 days', 'Ask me before you submit'];
  if(j.kind === 'applied') return ['Apply again', 'Can you redo this one?', 'What did you send?'];
  if(/closed|ruled|already|limit|duplicate/.test(j.kind)) return ['Why was it skipped?'];
  if(j.kind === 'ready' || j.kind === 'queued') return ['Use my general resume', 'Ask me before you submit'];
  return [link, 'Mark it sent'];
}
function messageItem(m){
  return h('li.' + m.who, null, h('span.who', {text:(m.who === 'you' ? 'You' : 'Talaria') + ' · ' + m.at}), h('p', {text:m.text}),
    m.quote && h('blockquote', {text:'“' + m.quote + '”'}), m.from && h('small', {text:m.from}));
}
function mailItem(m){
  return h('li.mailin', null, h('button.mailrow', {'data-f':'cm-' + m.id, onclick:function(){ opensInMail(m); }},
    h('span.who', null, h('b', {text:'Mail from ' + m.from}), h('span.quiet2', {text:m.at})), h('span.subj', {text:m.subject}), h('span.quote', {text:'“' + m.line + '”'})));
}
/* messages alone, or with the mails among them, oldest first */
function entries(j){
  var list = j.messages.filter(function(m){ return S.follow || !m.aboutMail; }).map(function(m){ return {ts:m.ts || 0, el:messageItem, v:m}; });
  if(S.mix === 'one') list = list.concat(mailsOf(j).reverse().map(function(m){ return {ts:m.ts, el:mailItem, v:m}; })).sort(function(a, b){ return a.ts - b.ts; });
  return list;
}
function talkName(j){ return S.mix === 'one' && S.follow ? 'Messages and mails' : 'Messages'; }
function messageBox(j, where, latest){
  var key = 'msg-' + j.id;
  var ta = h('textarea.field', {rows:'2', placeholder:j.kind === 'running' ? 'Tell it something before its next step' : 'Tell Talaria what to do about this job', 'aria-label':'Message', 'data-f':key + where, oninput:function(e){ S.drafts[key] = e.target.value; }});
  ta.value = S.drafts[key] || '';
  function send(){ var t = ta.value.trim(); if(!t){ ta.focus(); return; } S.drafts[key] = ''; ta.value = ''; say(j, t); }
  ta.addEventListener('keydown', function(e){ if(e.key === 'Enter' && !e.shiftKey && (!phone() || e.metaKey || e.ctrlKey)){ e.preventDefault(); send(); } });
  var all = entries(j), shown = latest ? all.slice(-latest) : all;
  return h('div.messages', null,
    latest && all.length > latest && h('button.link.earlier', {text:'All ' + all.length + (S.mix === 'one' && mailsOf(j).length ? ' messages and mails' : ' messages'), 'data-f':'earlier' + where, onclick:function(){ go('job', j.id, 'messages'); }}),
    shown.length ? h('ol.thread', null, shown.map(function(e){ return e.el(e.v); })) : null,
    S.thinking[j.id] && h('p.thinking', {role:'status'}, h('span.spin'), S.thinking[j.id]),
    h('div.compose', null, ta, btn('Send', send, '', {'data-f':key + where + 'send'})),
    h('div.suggest', {role:'group', 'aria-label':'Suggestions'}, suggestions(j).map(function(s){
      return h('button.chip', {'data-f':key + where + slug(s).slice(0, 30), onclick:function(){ say(j, s); }, text:s});
    })));
}
/* a small stand-in for the agent: it reads the message, then does the plain thing asked */
function say(j, text){
  var t = text.toLowerCase().trim();
  j.messages.push({who:'you', text:text, at:clock(), ts:NOW});
  /* a question asked back waits for one reply */
  var asked = j.ask; j.ask = null;
  function reply(wait, working, run){
    S.thinking[j.id] = working; refresh(); showBox();
    setTimeout(function(){
      if(JOBS.indexOf(j) < 0) return;
      delete S.thinking[j.id]; run(); refresh(); showBox();
      var m = j.messages[j.messages.length - 1]; if(m.who === 'agent') $('say').textContent = m.text;
    }, wait / Math.min(S.speed, 10));
  }
  function read_(run){ reply(900, 'Reading your message', run); }
  function answer(a, extra){ j.messages.push(Object.assign({who:'agent', text:a, at:clock(), ts:NOW}, extra || {})); }
  function front(note, msg){
    if(j.kind === 'running') return;
    j.outcome = 'applied'; moveTo(j, 'queued', true); touch(j); j.timeline.push([j.at, note]);
    if(!running()) startNext();
    if(msg) answer(msg + (running() === j ? ' Starting now.' : S.paused ? ' It is first in the queue, which is paused.' : ' It is first in the queue, after the job running now.'));
  }
  function twice(){ j.byWord = j.byMail = false; delete j.reply; delete j.maybe; front('You asked to apply again', 'Applying a second time, as you asked.'); }
  var no = /\?|don.t|do not|\bnot\b/.test(t);
  var plain = /\b(apply|send|submit) (it |this |to it )?(again|a second time)\b|\breapply\b/.test(t) && !no;
  var click = /apply link|just click|click it|https?:\/\//.test(t);
  var sent = /mark (it |this )?(as )?sent|i (already )?sent|it went through|it was sent/.test(t);
  if(asked && /^no\b/.test(t)) return read_(function(){ answer('Left as it is.'); });
  if(asked && asked.yes && /^yes\b/.test(t)) return read_(asked.yes);
  if(j.kind === 'running') return read_(function(){
    if(j.kind !== 'running') return answer('I had already finished by the time I read this.');
    if(sent) return answer('I am still applying to this one. Press Stop if you have sent it yourself.');
    if(/\?$/.test(t)) return answer(stepNow() + '.');
    if(click){ heard(text, ['Clicked the apply link you pointed to', 'I clicked the apply link, going on from there', 'Done, I clicked the apply link. Going on with the form.']); return answer('I see it. I will click it before anything else.'); }
    if(/before you submit|ask me/.test(t)){ heard(text); holdBeforeSubmit(); return answer('Understood. I will stop before Submit and wait for you.'); }
    if(/notice|salary|pay|resume/.test(t)){ heard(text); return answer(/notice/.test(t) ? 'Got it. I will use that for Notice period on the next page.' : 'Got it. I will use that before the next step.'); }
    j.ask = {yes:function(){ heard(text); answer('Got it. I will take that into account before the next step.'); }};
    answer('I am not sure what you want me to do with that. Should I use it for this application?');
  });
  if(sent) return reply(700, 'Reading your message', function(){
    if(j.kind === 'applied') return answer('It is already marked applied.');
    moveTo(j, 'applied'); touch(j); j.byWord = true; j.byMail = false; j.sent = j.sent || sentFor(j); j.sent.words = ''; delete j.sent.ref;
    j.timeline.push([j.at, 'You marked it sent']);
    answer('Done. Marked applied, noted as your word, since I saw no confirmation.');
  });
  if(/^(applied|duplicate|already)$/.test(j.kind)){
    if(plain) return read_(twice);
    if(/what .*(send|sent|tell|told)/.test(t)) return reply(900, 'Reading the record', function(){ answer(j.sent ? 'I sent ' + j.sent.resume + ' and answered 13 questions. You told them 18 lakh a year and 30 days notice. The answers are under Attempts.' : 'Nothing was sent this time.'); });
    if(/skip|why/.test(t) && j.kind !== 'applied') return reply(900, 'Reading the record', function(){ answer(story(j) + '.'); });
    return read_(function(){
      j.ask = {yes:twice};
      answer((/again|redo|once more|retry|resend|apply|click/.test(t) ? 'This one is already sent.' : 'I am not sure what you want done, and this one is already sent.') + ' Should I apply a second time? ' + j.company + ' would get two applications.');
    });
  }
  if(click) return reply(1000, 'Reading your message', function(){ j.why = ''; front('You pointed to the apply link', 'Thanks. I will go back to their page and click it.'); });
  if(/code/.test(t) && /mail/.test(t) && j.kind === 'code') return reply(1800, 'Looking in Mail for ' + j.company, function(){
    answer('I found it and entered it.', {quote:'Your code is 482 913. It works for 20 minutes.', from:'From no-reply@litware.example.com, today 09:12'}); S.drafts[j.id + '-code'] = '482913'; j.outcome = 'code'; moveTo(j, 'queued', true); touch(j); j.timeline.push([j.at, 'Code found in your mail']); if(!running()) startNext(); });
  if(/\bmail/.test(t)){
    if(!S.follow) return read_(function(){ answer('I do not follow replies in Mail. Turn it on in Settings, or say “Mark it sent” if you know it arrived.'); });
    return reply(2200, 'Looking in Mail for ' + j.company, function(){
      if(!settle()) answer('I found no mail from ' + j.company + ' that says it arrived. I changed nothing. If one comes, I will mark the job applied.');
      else answer('Found it, so I marked the job applied.', {quote:j.sent.words, from:'From careers@trey.example.com'});
    });
  }
  if(/resume/.test(t)) return reply(700, 'Reading your message', function(){ j.resume = /general/.test(t) ? 'General' : 'Product engineering'; answer('I will use your ' + j.resume.toLowerCase() + ' resume.'); });
  if(/before you submit|ask me|review/.test(t)) return reply(700, 'Reading your message', function(){ j.review = true; answer('I will fill it and wait for you before sending.'); });
  if(/\b(try|start|retry|continue|apply|go on|go ahead|run)\b/.test(t) && !no) return read_(function(){ front('You asked it to go on', 'Going on with it.'); });
  if(/\?$/.test(t)) return reply(900, 'Reading the record', function(){
    answer(/wrong/.test(t) ? (j.why || 'A field would not take its value.') + ' Nothing was sent. If you have the apply link, tell me.' : /skip|why/.test(t) ? 'The posting says: “' + (j.quote || 'nothing that rules you out') + '”' : stands(j).join('. ') + '.');
  });
  read_(function(){
    var what = j.kind === 'ready' ? 'start this job' : j.kind === 'queued' ? 'run this one next' : j.kind === 'unclear' ? null : 'try this job again';
    j.ask = {yes:what && function(){ front('You said to go on', 'Going on with it.'); }};
    answer('I am not sure what you want done. ' + (what ? 'Should I ' + what + '?' : 'Should I mark it sent, or apply again?'));
  });
}
/* keeps the box and the newest reply in view inside an open dialog */
function showBox(){
  var top = stack[stack.length - 1], c = top && top.node.querySelector('.suggest');
  if(c && !/\blive1\b/.test(top.cls)) c.scrollIntoView({block:'nearest'});
}

/* ---------- the dialog ---------- */
function jobKeys(){
  var seen = [];
  by('[data-open]', $('col')).forEach(function(x){ var id = x.getAttribute('data-open'); if(seen.indexOf(id) < 0) seen.push(id); });
  return seen;
}
/* what the window puts the cursor on */
function readyFor(j){
  if(maybeMail(j)) return '.maybe .btn';
  return !replied(j) &&{questions:'.q .chip, .q input', decision:'.q .chip', code:'input.code', stuck:'.compose textarea'}[j.kind] || '[data-main]';
}
/* walk: opened from a row's button, so it goes through the jobs that wait */
function openJob(id, walk){
  if(!find(id)) return;
  var keys = walk ? waitingList().map(function(j){ return j.id; }) : jobKeys();
  if(keys.indexOf(id) < 0) keys = [id];
  var i = keys.indexOf(id);
  function ready(){
    var target = walk && l.node.querySelector(readyFor(find(keys[i])));
    if(!target){ l.node.focus({preventScroll:true}); return; }
    target.focus({preventScroll:true}); if(!target.closest('.mf')) target.scrollIntoView({block:'center'});
  }
  /* finishing one brings the next that waits into its place */
  function after(){
    if(!walk || stageOf(find(keys[i])) === 'needs' || stack[stack.length - 1] !== l) return;
    keys.splice(i, 1);
    if(!keys.length) return closeLayer(l);
    i %= keys.length; l.draw(l); l.node.querySelector('.mbody').scrollTop = 0; ready();
  }
  var l = openLayer('modal', 'Job', function(l){
    var j = find(keys[i]); if(!j){ closeLayer(l); return; }
    var a = stateActions(j), named = j.read || j.named;
    if(a[0]) a[0].addEventListener('click', after);
    var grab = h('div.grab', {'aria-hidden':'true'});
    var hd = h('header.mh', null, tile('apply'), h('b', {text:'Auto Apply'}), h('span.pos', {text:keys.length > 1 ? (i + 1) + ' of ' + keys.length : ''}),
      keys.length > 1 && ibtn('Previous job', 'back', function(){ l.step(-1); }, {disabled:i === 0, title:'Previous (K)'}),
      keys.length > 1 && ibtn('Next job', 'chevron', function(){ l.step(1); }, {disabled:i === keys.length - 1, title:'Next (J)'}),
      ibtn('Close', 'close', function(){ closeLayer(l); }));
    var body = h('div.mbody', null, h('div.mc', null,
      h('h2', {id:'m-title', text:named ? j.title : j.host.replace('www.','') + ', ' + shortPath(j)}),
      h('p.sub', {text:named ? j.company + (j.place ? ' · ' + j.place : '') : 'Not read yet'}),
      standsEl(j),
      stateBody(j, 'd'),
      keyFacts(j),
      mailsBlock(j),
      h('div.block', null, h('h3', {text:talkName(j)}), messageBox(j, 'd', 4))));
    var foot = h('footer.mf', null, a[0], a[1], h('span.grow'), btn('Open full page', function(){ go('job', j.id); }, a[0] ? '.plain' : '.primary', {'data-f':'full', 'data-main':a[0] ? null : true}));
    add(clear(l.node), [grab, hd, body, foot]);
    sheetSwipe(l, [grab, hd]);
    var x = null, y = 0;
    body.addEventListener('pointerdown', function(e){ x = phone() && !e.target.closest('input,textarea,button,select') ? e.clientX : null; y = e.clientY; });
    body.addEventListener('pointerup', function(e){ if(x === null) return; var dx = e.clientX - x; x = null; if(Math.abs(dx) > 70 && Math.abs(dx) > Math.abs(e.clientY - y) * 2) l.step(dx < 0 ? 1 : -1); });
  });
  l.step = function(d){
    var k = i + d; if(k < 0 || k >= keys.length) return;
    i = k; var f = document.activeElement.getAttribute('data-f'); l.draw(l); l.node.querySelector('.mbody').scrollTop = 0;
    if(walk) return ready();
    focusKey(f); if(!l.node.contains(document.activeElement)) l.node.focus({preventScroll:true});
  };
  ready();
}

/* ---------- the full page ---------- */
var SECTIONS = [['job','Job'],['attempts','Attempts'],['messages','Messages']];
function sec(title){ return h('div.psec', null, h('h2', {text:title}), Array.prototype.slice.call(arguments, 1)); }
function companyName(j){
  if(S.renaming === j.id){
    var inp = h('input.field', {value:j.company, 'aria-label':'Company name', 'data-f':'coname'});
    var save = function(){ var v = inp.value.trim(); if(!v) return inp.focus(); var was = j.company; S.renaming = null; j.company = v; refresh(); focusKey('rename'); toast('Company name corrected.', function(){ j.company = was; refresh(); }); };
    inp.addEventListener('keydown', function(e){ if(e.key === 'Enter'){ e.preventDefault(); save(); } if(e.key === 'Escape'){ e.preventDefault(); e.stopPropagation(); S.renaming = null; refresh(); focusKey('rename'); } });
    return h('div.rename', null, inp, btn('Save', save, '.primary'), btn('Cancel', function(){ S.renaming = null; refresh(); }));
  }
  var n = otherJobs(j);
  return h('span.cofact', null, h('span', {text:j.company}),
    h('button.link', {text:'Correct the name', 'data-f':'rename', onclick:function(){ S.renaming = j.id; refresh(); var i = document.querySelector('[data-f="coname"]'); if(i){ i.focus(); i.select(); } }}),
    n > 0 && h('button.link', {text:n + (n === 1 ? ' other job here' : ' other jobs here'), 'data-f':'others', onclick:function(){ clearFilters(); S.cf.job = {values:[j.company]}; go('apply'); }}));
}
function facts(j){
  if(!j.read) return h('aside.facts2', {'aria-label':'Facts'}, keyFacts(j));
  var f = j.facts;
  return h('aside.facts2', {'aria-label':'Facts'}, dl([['Company', companyName(j)], ['Pay', f.pay], ['Experience', f.exp], ['Place', f.place], ['Office', f.office || f.mode], ['Applied through', 'LinkedIn, then ' + siteOf(j)], ['Job number', f.jobno], ['Posted', f.posted], ['Closes', f.closes], ['Contact', f.contact], ['Applicants', f.applicants], ['Interview', f.interview]]));
}
function description(j){
  var d = j.desc;
  if(!d) return sec('Description', h('p.sub', {text:'It is read when the job runs. Nothing is opened before that.'}));
  function part(title, body){ return [h('h3', {text:title}), body]; }
  return sec('Description',
    h('p', {text:d.summary}), part('What you will do', bullets(d.duties)), part('Must have', bullets(d.must)), part('Nice to have', bullets(d.nice)),
    part('Skills', h('div.tags', null, d.skills.map(function(s){ return h('span', {text:s}); }))), part('About the company', h('p', {text:d.about})),
    h('div.note', null, h('b', {text:'The company’s page leads. Where LinkedIn differs:'}), bullets(d.diff)),
    h('details', null, h('summary', {'data-f':'original', text:'Original text of the posting'}), h('pre', {text:d.original})));
}
function jobTab(j){
  var a = stateActions(j), card = standsEl(j, '.card2');
  add(card, [stateBody(j, 'p'), h('div.actions', null, a)]);
  var left = [card];
  var mails = mailsOf(j);
  if(S.mix === 'apart' && mails.length) left.push(h('div.psec.top', null, h('h2', {text:'Mails'}), h('div.mails', null, mails.map(mailRowOf))));
  else if(notFollowed(j)) left.push(h('div.psec.top', null, notFollowed(j)));
  if(j.timeline.length) left.push(h('div.psec.top', null, h('h2', {text:'Timeline'}), h('ol.timeline', null, j.timeline.map(function(t){ return h('li', null, h('span.d', {text:t[0]}), h('span', {text:t[1]})); }))));
  left.push(description(j));
  if(j.fit){ var c = fitCount(j); left.push(sec('How you fit', h('p.sub', {text:c.met + ' met, ' + c.partly + ' partly, ' + c.missing + ' missing. For your information: this never stops a job.'}), fitList(j.fit))); }
  if(j.watch) left.push(sec('Watch out for', j.watch.map(function(w){ return h('div.watch', null, icon('alert'), h('div', null, h('b', {text:w.what}), h('blockquote', {text:'“' + w.quote + '”'}))); })));
  if(j.sent || j.told && j.told.length) left.push(sec(j.sent ? 'What was sent' : 'What you told them',
    j.sent && dl([['Resume', j.sent.resume], ['Reference', j.sent.ref]]),
    j.told && j.told.length ? dl(j.told) : null,
    j.sent && j.sent.long.map(function(q){ return h('div.long', null, h('h3', {text:q[0]}), h('p', {text:q[1]})); }),
    j.sent && j.sent.words && h('div.long', null, h('h3', {text:j.byMail ? 'Confirmation, from their mail' : 'Confirmation'}), h('blockquote', {text:'“' + j.sent.words + '”'}))));
  return h('div.over', null, h('div.ov-main', null, left), facts(j));
}
/* each action as it happened; one that filled something opens to the questions and values */
function actionList(key, acts){
  return h('ol.steps2.livesteps', {'aria-label':'Actions'}, acts.map(function(s, i){
    var k = key + ':' + i, body = h('span', {text:s[1]});
    if(s[2]){
      var d = h('details', {open:!!S.open[k], ontoggle:function(){ S.open[k] = d.open; }}, h('summary', {'data-f':'act-' + slug(k), text:s[1]}), answerList(s[2]));
      body = d;
    }
    return h('li', null, h('span.d', {text:mmss(s[0])}), body);
  }));
}
function notYet(j, title, text){ return h('div.empty', null, h('h2', {text:title}), h('p', {text:text}), j.kind === 'ready' && btn('Start now', function(){ startJobs([j]); }, '.primary')); }
function bullets(l){ return h('ul.bul', null, l.map(function(x){ return h('li', {text:x}); })); }
function attemptCard(j, a, i, newest){
  var key = j.id + ':' + i, open = S.open[key] === undefined ? newest : S.open[key];
  var last = a.pages.length - 1, firstForm = a.pages.map(function(p){ return !!p.forms; }).indexOf(true);
  var n = S.page[key] !== undefined ? S.page[key] : a.pages[last].name === 'Confirmation' && firstForm >= 0 ? firstForm : last;
  var p = a.pages[n], cap = 'Attempt ' + (i + 1) + ', ' + p.name;
  var d = h('details.attempt', {open:open, ontoggle:function(){ S.open[key] = d.open; }},
    h('summary', {'data-f':'attempt' + i}, h('b', {text:'Attempt ' + (i + 1)}), h('span.result.' + a.tone, {text:a.result}), h('span.sub', {text:a.start + ' · ' + a.dur + ' · AI cost ' + a.cost})),
    h('div.pages', {role:'group', 'aria-label':'Pages of attempt ' + (i + 1)}, a.pages.map(function(x, k){
      return h('button.pg', {'aria-pressed':String(k === n), 'data-f':'pg' + i + '-' + k, onclick:function(){ S.page[key] = k; refresh(); }},
        h('span.pgart', {'aria-hidden':'true', html:pageArt(j, x.after)}), h('span', {text:x.name}));
    })),
    h('h3', {text:p.name}),
    h('p.said', {text:p.say}),
    h('div.shots' + (p.forms ? '' : '.one'), null, p.forms ? [shot(j, p.before, cap + ', before filling', 'Before filling'), shot(j, p.after, cap + ', after filling', 'After filling')] : shot(j, p.after, cap, 'What it saw. Nothing to fill on this page.')),
    actionList(key + ':' + n, p.steps));
  return d;
}
var SECTION = {
  job:jobTab,
  attempts:function(j){
    var live = j.kind === 'running';
    if(!j.attempts.length && !live) return notYet(j, 'No attempts yet', 'Each go at this job is kept here, with its pictures and what was done.');
    return h('div.doc', null,
      live && h('div.attempt.now', null, h('h2', {text:'Attempt ' + (j.attempts.length + 1) + ', running now'}), h('p.said', {'data-live':'step', text:stepNow()}), actionList('live-' + j.id + '-' + j.attempts.length, actsSoFar()), btn('Watch it', openLive)),
      j.attempts.map(function(a, i){ return attemptCard(j, a, i, !live && i === j.attempts.length - 1); }).reverse());
  },
  messages:function(j){ return h('div.doc', null, !entries(j).length && h('p.sub', {text:'Say what you know or what you want done. Your message is enough.'}), messageBox(j, 'p')); }
};
function answerList(rows){
  return h('dl.answers', null, rows.map(function(r){ return h('div', null, h('dt', {text:r[0]}), h('dd', null, h('span', {text:r[1]}), h('span.src', {text:r[2]}))); }));
}
VIEWS.job = function(){
  var j = find(S.job);
  if(!j){ S.view = 'apply'; return VIEWS.apply(); }
  var named = j.read || j.named;
  if(!SECTION[S.section]) S.section = 'job';
  var tabs = h('div.ptabs', {role:'tablist', 'aria-label':'Sections'}, SECTIONS.map(function(s){
    return h('button', {role:'tab', 'aria-selected':String(S.section === s[0]), tabindex:S.section === s[0] ? '0' : '-1', 'data-f':'sec-' + s[0], text:s[0] === 'messages' ? talkName(j) : s[1], onclick:function(){ S.section = s[0]; refresh(); focusKey('sec-' + s[0]); },
      'aria-label':s[0] === 'messages' ? talkName(j) : null,
      onkeydown:function(e){ if(e.key !== 'ArrowRight' && e.key !== 'ArrowLeft') return; e.preventDefault(); var i = SECTIONS.map(function(x){ return x[0]; }).indexOf(S.section); S.section = SECTIONS[(i + (e.key === 'ArrowRight' ? 1 : 2)) % 3][0]; refresh(); focusKey('sec-' + S.section); }});
  }));
  return {head:headBar(named ? j.company : j.host.replace('www.',''), '', null, true),
    body:[h('div.ptitle', null, h('h2', {text:named ? j.title : j.path}), h('p', null, stateEl(j), h('span.sub', {text:(j.place ? ' · ' + j.place : '') + ' · ' + j.at}))), tabs, h('div', {role:'tabpanel', 'aria-label':S.section}, SECTION[S.section](j))]};
};

