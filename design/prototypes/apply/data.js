'use strict';
/* Every person, company, link and figure here is invented. */
var ME = {first:'Sam', last:'Rivera', email:'sam@example.com', phone:'+00 90000 12345', city:'Pune'};
/* "Today" in this prototype is Thursday 24 December, so the week has days still to come. */
var NOW = 10 * 60 + 24;
var WD = ['Sun','Mon','Tue','Wed','Thu','Fri','Sat'], MO = ['Jan','Feb','Mar','Apr','May','Jun','Jul','Aug','Sep','Oct','Nov','Dec'];
function dateOf(off){ return new Date(Date.UTC(2026, 11, 24 - off)); }
function shortDate(off){ var d = dateOf(off); return d.getUTCDate() + ' ' + MO[d.getUTCMonth()]; }
function dayName(off){ return WD[dateOf(off).getUTCDay()] + ' ' + shortDate(off); }
function dayLabel(off){ return off === 0 ? 'Today' : off === 1 ? 'Yesterday' : dayName(off); }
function hhmm(m){ return ('0' + Math.floor(m / 60) % 24).slice(-2) + ':' + ('0' + Math.floor(m % 60)).slice(-2); }
/* a job stands on the day it last changed state */
function stamp(j, off, min){ j.day = off; j.min = min; j.ts = -off * 1440 + min; j.at = off === 0 ? hhmm(min) : off === 1 ? 'Yesterday' : shortDate(off); return j; }

/* group: where it sits. icon and tone: its mark. act: the one button when it needs you. */
var KINDS = {
  questions:{state:'Needs answers', group:'needs', icon:'q', tone:'ask', act:'Answer'},
  review:{state:'Ready to send', group:'needs', icon:'eye', tone:'ask', act:'Review'},
  captcha:{state:'Captcha', group:'needs', icon:'shield', tone:'ask', act:'Open page'},
  code:{state:'Needs a code', group:'needs', icon:'mail', tone:'ask', act:'Enter code'},
  unclear:{state:'Not confirmed', group:'needs', icon:'warn', tone:'bad', act:'Check mail'},
  stuck:{state:'Stuck', group:'needs', icon:'warn', tone:'bad', act:'Tell it'},
  decision:{state:'Needs a choice', group:'needs', icon:'fork', tone:'ask', act:'Choose'},
  running:{state:'Applying', group:'next', icon:'apply', tone:'go'},
  queued:{state:'Queued', group:'next', icon:'clock', tone:'calm'},
  trouble:{state:'Waiting to retry', group:'next', icon:'warn', tone:'ask'},
  ready:{state:'Ready', group:'ready', icon:'plus', tone:'calm'},
  stopped:{state:'Stopped by you', group:'ready', icon:'pause', tone:'calm'},
  applied:{state:'Applied', group:'done', icon:'check', tone:'ok'},
  duplicate:{state:'Duplicate', group:'done', icon:'copy', tone:'calm'},
  already:{state:'Already applied', group:'done', icon:'copy', tone:'calm'},
  limit:{state:'Company limit', group:'done', icon:'ban', tone:'calm'},
  closed:{state:'Closed', group:'done', icon:'ban', tone:'calm'},
  ruled:{state:'Ruled out', group:'done', icon:'ban', tone:'calm'}
};
/* what a later release would hear back by mail */
var REPLIES = {
  received:{state:'Received', icon:'check', tone:'ok'}, asks:{state:'Asks you', icon:'clock', tone:'ask'},
  interview:{state:'Interview', icon:'eye', tone:'ok'}, rejected:{state:'Rejected', icon:'ban', tone:'calm'}
};
var RESUMES = ['Best match','Product engineering','General'];

function slug(s){ return s.toLowerCase().replace(/[^a-z0-9]+/g,'-').replace(/^-|-$/g,''); }
function resumeFile(j){ return j.resume === 'General' ? 'Sam_Rivera_General.pdf' : 'Sam_Rivera_Product.pdf'; }
function siteOf(j){ return j.site || 'Workday'; }

function describe(j){
  var c = j.company, t = j.title;
  return {
    summary:c + ' is looking for a ' + t + ' to build and look after the screens its customers use every day, together with a team of six.',
    duties:['Build new parts of the web product from sketch to release','Keep the shared components tidy and documented','Work with design and support on what to fix first','Review other people’s changes and help newer engineers'],
    must:['2 years or more building web applications','Strong TypeScript and React','Comfortable with REST APIs','Writes tests for what they ship'],
    nice:['Has run a design system','Some Rust or Go on the server','Experience with payments'],
    skills:['TypeScript','React','REST','Testing','CSS'],
    about:c + ' makes scheduling and billing tools for small businesses. About 300 people, with offices in Pune and Bengaluru.',
    diff:['Experience: the company says 2 to 4 years. LinkedIn said 3 years or more.','The company names a team of six. LinkedIn did not.'],
    original:'About the job\nWe are hiring a ' + t + '! Join ' + c + ' and make an impact.\nShow more\nResponsibilities: build, ship, repeat.\nRequirements: 3+ years, TypeScript, React, REST, testing.\nSet alert for similar jobs\nPeople also viewed\nEnglish (US)  Deutsch  Español  Français  Italiano  Português'
  };
}
var REQS = [
  ['2 years or more building web applications','Your resume shows 3 years, from 2023.'],
  ['Strong TypeScript and React','Used in both roles on your resume.'],
  ['Comfortable with REST APIs','You built the billing API in your last role.'],
  ['Writes tests for what they ship','Your resume names unit tests, not end to end tests.'],
  ['Has run a design system','You built shared components, without owning a whole system. Nice to have.'],
  ['Experience with payments','Nothing in your profile or resume. Nice to have.']
];
function fitFor(j){
  var met = [3,5,4,6,2][j.seq % 5];
  return REQS.map(function(r, i){
    var level = i < met ? 'met' : i === met ? 'partly' : 'missing';
    return {req:r[0], level:level, why:level === 'met' && i > 2 ? 'Shown in your last role.' : level !== 'met' && i < 3 ? 'Only part of this shows on your resume.' : r[1]};
  });
}
var PLACES = ['Pune','Bengaluru','Remote','Hyderabad','Mumbai','Chennai','Gurugram'];
function read(j, extra){
  var n = j.seq;
  j.read = true;
  j.place = j.place || PLACES[n * 3 % PLACES.length];
  j.facts = {place:j.place};
  if(j.place !== 'Remote'){ if(n % 4 === 1) j.facts.mode = 'Hybrid'; else j.facts.office = (2 + n % 3) + ' days a week in the office'; }
  if(n % 3 !== 2) j.facts.pay = (12 + n * 5 % 14) + ' to ' + (18 + n * 5 % 14) + ' lakh';
  if(n % 6 !== 5) j.facts.exp = ['2 to 4 years','1 to 3 years','3+ years','2+ years'][n % 4];
  j.facts.jobno = 'R-' + (10400 + n * 37 % 8000);
  j.facts.posted = shortDate((j.day || 0) + 2 + n % 9);
  if(n % 4 === 0) j.facts.closes = '15 Jan';
  if(n % 5 === 1) j.facts.contact = 'careers@' + slug(j.company).split('-')[0] + '.example';
  if(n % 2 === 0) j.facts.applicants = String(40 + n % 160) + ' so far';
  if(n % 3 === 0) j.facts.interview = 'Call, coding task, two interviews';
  if(n % 7 !== 3) j.fit = fitFor(j);
  j.desc = describe(j);
  j.site = ['Workday','Greenhouse','Lever','Workday'][n % 4];
  if(n % 3 === 1) j.watch = [{what:'Asks you to stay 18 months', quote:'Joiners agree to a service commitment of 18 months.'}];
  for(var k in (extra || {})) j[k] = extra[k];
  return j;
}
var ANSWERS = function(j){ return [
  {page:'Your details', rows:[['First name', ME.first, 'Your profile'],['Email', ME.email, 'Your profile'],['Last name', ME.last, 'Your profile'],['Phone', ME.phone, 'Your profile'],['City', ME.city, 'Your profile'],['Resume', resumeFile(j), 'From your resume']]},
  {page:'Experience', rows:[['Current company', 'Adatum', 'From your resume'],['Years of experience', '3', 'Worked out'],['Notice period', '30 days', 'Your profile'],['Are you allowed to work in India?', 'Yes', 'Your profile']]},
  {page:'Questions', rows:[['Why ' + j.company + '?', 'I have spent three years building tools that small teams use all day. ' + j.company + ' does that for businesses that have no one to build it for them, and I would like to help.', 'Usual answer'],['How did you hear about us?', 'LinkedIn', 'Worked out'],['Expected salary', '18 lakh a year', 'You']]}
]; };
/* "Filled First name, Email and 3 more" */
function filled(rows){
  var n = rows.map(function(r){ return r[0]; });
  return 'Filled ' + (n.length < 3 ? n.join(' and ') : n[0] + ', ' + n[1] + ' and ' + (n.length - 2) + ' more');
}
/* The pages of an application: the agent's sentence, then each action, with what it filled. */
var PAGES = [
  {id:'board', name:'Posting', say:'Read the posting, now going to the company’s site', acts:function(){ return [['Opened the posting'],['Read the posting: title, place and 4 requirements'],['Pressed Apply on the posting']]; }},
  {id:'company', name:'Company site', say:'Read the company’s own version, now opening their form', acts:function(){ return [['Moved to the company’s site'],['Read the company’s version of the description'],['Pressed Apply for this job']]; }},
  {id:'form1', name:'Page 1', forms:true, full:{fill:5, upload:true, press:true}, say:'Filled your details and uploaded the resume, now filling Experience', acts:function(a){ var r = a[0].rows.slice(0, 5); return [[filled(r), r],['Uploaded your resume', a[0].rows.slice(5)],['Pressed Next']]; }},
  {id:'form2', name:'Page 2', forms:true, full:{fill:4, press:true}, say:'Filled your experience, now on the last page', acts:function(a){ var r = a[1].rows.slice(0, 3); return [[filled(r), r],['Answered the work permit question', a[1].rows.slice(3)],['Pressed Next']]; }},
  {id:'form3', name:'Page 3', forms:true, full:{fill:4, press:true}, say:'Everything is filled, so I pressed Submit', acts:function(a){ var r = a[2].rows.slice(1); return [['Wrote 1 long answer', a[2].rows.slice(0, 1)],[filled(r.slice().reverse()), r],['Pressed Submit application']]; }},
  {id:'confirm', name:'Confirmation', say:'They confirmed it, the application is sent', acts:function(){ return [['Saw the confirmation']]; }}
];
/* stop: the last page reached; how: its picture when it ended; done: actions kept on it; last and say: what ended it */
function attempt(j, o){
  var a = Object.assign({day:0, min:9 * 60 + 10, sec:108, usd:0.21, result:'Applied', tone:'ok', stop:'confirm'}, o);
  var at = PAGES.map(function(p){ return p.id; }).indexOf(a.stop), t = 0, ans = ANSWERS(j);
  a.start = dayLabel(a.day) + ', ' + hhmm(a.min); a.dur = durText(a.sec); a.cost = '$' + a.usd.toFixed(2);
  a.pages = PAGES.slice(0, at + 1).map(function(p, i){
    var end = i === at, acts = p.acts(ans);
    if(end && a.done != null) acts = acts.slice(0, a.done);
    if(end && a.last) acts = acts.concat([[a.last]]);
    var after = Object.assign({page:p.id}, p.full, end ? a.how : null);
    return {name:p.name, forms:!!p.forms, before:{page:p.id, fill:0}, after:after, say:end && a.say || p.say, steps:acts.map(function(x){ var at_ = t; t += 7; return [at_, x[0], x[1]]; })};
  });
  return a;
}
function durText(sec){ return sec >= 60 ? Math.floor(sec / 60) + ' min ' + Math.floor(sec % 60) + ' s' : Math.max(1, Math.round(sec)) + ' s'; }
function told(){ return [['Pay expected','18 lakh a year'],['Notice period','30 days'],['Can start','Early February']]; }

var SEQ = 0;
function makeJob(o){
  var n = ++SEQ;
  var j = Object.assign({seq:n, id:'j' + n, review:false, resume:'Best match', messages:[], timeline:[], attempts:[]}, o);
  if(!j.url){
    j.host = j.host || (j.company ? 'careers.' + slug(j.company).split('-')[0] + '.example.com' : 'jobs.example.com');
    j.path = j.path || '/jobs/' + (4100 + n * 71 % 5000);
    j.url = 'https://' + j.host + j.path;
  }
  j.added = j.added || n;
  return stamp(j, j.day || 0, j.min == null ? NOW : j.min);
}
var SAID = ['Thank you, we have received your application','Your application has been submitted','Thanks for applying. We will be in touch','Application sent successfully'];
function sentFor(j){
  return {resume:resumeFile(j), long:[['Why ' + j.company + '?', ANSWERS(j)[2].rows[0][1]]], words:SAID[j.seq % 4] + '.', ref:j.seq % 6 === 4 ? '' : 'APP-' + (52000 + j.seq * 113 % 40000)};
}
/* a job whose posting has been read, with its attempts and history */
function job(o){
  var j = makeJob(o), n = o.tries || 1;
  delete j.tries;
  read(j);
  var sec = 70 + j.seq * 17 % 90, usd = 0.12 + (j.seq * 7 % 18) / 100;
  var ENDS = {applied:{}, questions:{say:'Your profile has no answer to one question, so I stopped to ask you', stop:'form3', done:1, how:{page:'question', fill:1, press:false}, last:'Found a question your profile does not answer', result:'Stopped to ask you', tone:'wait'},
    review:{say:'Everything is filled. You asked to see it, so I did not press Submit', stop:'form3', done:2, how:{press:false}, last:'Stopped before Submit, as you asked', result:'Filled, waiting for you', tone:'wait'},
    captcha:{say:'The page asks to prove a person is there, which only you can do', stop:'form3', done:2, how:{page:'captcha', press:false}, last:'The page asks you to prove you are a person', result:'Stopped at a captcha', tone:'wait'},
    code:{say:'The site mailed you a code, and I need it to go on', stop:'form1', done:0, how:{page:'codepage'}, last:'The site mailed a code to sam@example.com', result:'Waiting for a code sent by mail', tone:'wait'},
    unclear:{say:'I pressed Submit, but the page went blank, so I cannot say it arrived', stop:'form3', how:{page:'blank'}, last:'The page went blank. No confirmation appeared', result:'Sent, but no confirmation appeared', tone:'bad'},
    stuck:{say:'The start date box refused every value I tried, so I stopped', stop:'form2', done:1, how:{badDate:true, press:false}, last:'The start date box refused every value', result:'Stuck on the start date', tone:'bad'},
    decision:{say:'Two openings match this posting, so I stopped to ask which', stop:'company', done:2, how:{page:'choose'}, last:'Found two openings that match', result:'Stopped to ask you', tone:'wait'},
    stopped:{say:'You stopped me, so nothing was sent', stop:'form2', done:1, how:{press:false}, last:'You pressed Stop. Nothing was sent', result:'You stopped it before sending', tone:'wait'},
    trouble:{say:'The AI limit was reached, so I will try again later', stop:'company', done:1, how:{}, last:'The AI limit was reached', result:'Waiting for the AI limit', tone:'wait'},
    duplicate:{say:'You already applied to this job, so I filled nothing', stop:'company', done:1, how:{}, last:'This is a job you already applied to. Nothing was filled', result:'Duplicate, nothing sent', tone:'wait'},
    already:{say:'The site says you have already applied, so I filled nothing', stop:'company', done:2, how:{}, last:'The site says you have already applied', result:'Already applied', tone:'wait'},
    limit:{say:'The company limits applications, so I filled nothing', stop:'company', done:2, how:{}, last:'The site says its limit is reached', result:'Company limit', tone:'wait'},
    closed:{say:'The role is closed, so I filled nothing', stop:'company', done:1, how:{page:'closed'}, last:'The role is closed. Nothing was filled', result:'Closed before anything was filled', tone:'wait'},
    ruled:{say:'The posting rules you out, so I filled nothing', stop:'board', done:2, how:{}, last:'Ruled out by your limits', result:'Ruled out, nothing filled', tone:'wait'}};
  var end = ENDS[j.kind];
  if(end){
    var quick = /closed|ruled|duplicate|already|limit/.test(j.kind);
    for(var i = 1; i < n; i++) j.attempts.push(attempt(j, {say:'A field on page 1 would not take its value, so I started again', day:j.day, min:Math.max(0, j.min - (n - i) * 6), sec:41 + j.seq % 50, usd:0.06 + (j.seq % 9) / 100, stop:'form1', done:1, how:{press:false}, last:'A field would not take its value. Started again', result:'Stuck on page 1, started again', tone:'bad'}));
    j.attempts.push(attempt(j, Object.assign({day:j.day, min:j.min, sec:quick ? 14 + j.seq % 20 : sec, usd:quick ? 0.03 : usd}, end)));
  }
  if(j.kind === 'applied'){ j.sent = j.sent || sentFor(j); j.told = told(); j.answers = ANSWERS(j); }
  if(/questions|review|captcha|unclear|stuck|stopped|code/.test(j.kind)){ j.answers = ANSWERS(j).slice(0, j.kind === 'code' ? 1 : j.kind === 'stuck' || j.kind === 'stopped' ? 2 : 3); j.told = told(); }
  var d = shortDate(j.day);
  j.timeline = [[d,'You added the link'],[d,'Posting read'],[d,j.kind === 'applied' ? 'Sent, and the confirmation was seen' : KINDS[j.kind].state]];
  return j;
}

/* one mail from a job's company, "later" days after it was sent */
function mailFrom(j, subject, line, later, min){
  var off = Math.max(0, j.day - (later || 0)), at = min == null ? j.min + 3 : min;
  if(off === 0) at = Math.min(at, NOW);
  return {id:j.id + '-' + slug(subject), from:j.company + ' Careers', address:'careers@' + slug(j.company).split('-')[0] + '.example.com', subject:subject, line:line,
    ts:-off * 1440 + at, at:off === 0 ? hhmm(at) : off === 1 ? 'Yesterday' : shortDate(off), body:['Hi Sam,', line, j.company + ' hiring team']};
}
/* what a job heard back: its state, and its mails newest first */
function heard_(j, t, line, sentence, later){
  var first = mailFrom(j, 'We have your application', 'Thank you, we have received your application for ' + j.title + '.', 0);
  j.reply = {t:t, line:line};
  j.mails = t === 'received' ? [mailFrom(j, 'Your application', sentence, 0, j.min + 40)]
    : [mailFrom(j, t === 'asks' ? 'A next step for ' + j.title : t === 'interview' ? 'Interview for ' + j.title : 'Your application for ' + j.title, sentence, later || 0, j.min + 40), first];
}
function sampleJobs(){
  SEQ = 0;
  var L = [];
  function push(j){ L.push(j); return j; }
  function h(t){ var p = t.split(':'); return +p[0] * 60 + +p[1]; }

  /* needs you */
  var a = push(job({id:'ask', company:'Northwind', title:'Product Engineer', kind:'questions', day:0, min:h('9:48')}));
  a.questions = [{q:'What salary do you expect?', key:'Expected salary', options:['16 lakh a year','18 lakh a year','20 lakh a year'], saved:'your profile'},
    {q:'Are you willing to move to Bengaluru?', key:'Willing to move', options:['Yes','No'], saved:'your profile'}];
  a.answers = ANSWERS(a).slice(0,2);
  push(job({id:'review', company:'Contoso Pharmaceuticals and Advanced Diagnostics International', title:'Software Engineer II, Clinical Trial Data Platform and Reporting', host:'careers.contoso.example.com', kind:'review', review:true, day:1, min:h('17:30')}));
  push(job({id:'captcha', company:'Woodgrove Bank', title:'Software Engineer', kind:'captcha', day:2, min:h('14:05')}));
  push(job({id:'code', company:'Litware', title:'Junior Platform Engineer', kind:'code', day:0, min:h('9:12')}));
  push(job({id:'unclear', company:'Trey Research', title:'Data Engineer', kind:'unclear', day:1, min:h('9:12')}));
  var s = push(job({id:'stuck', company:'Blue Yonder', title:'Backend Engineer', kind:'stuck', day:3, min:h('16:02'), tries:2}));
  s.why = 'The start date box on page 2 refused every value.';
  var dc = push(job({id:'decision', company:'Humongous Insurance', title:'Frontend Developer', kind:'decision', day:2, min:h('11:40')}));
  dc.questions = [{q:'Two openings match, Pune or Remote?', key:'Which opening', options:['Pune','Remote'], saved:'this job only'}];

  /* up next: the running job, the queue, then what waits to be started */
  [['run','Fabrikam','Frontend Engineer','www.linkedin.example.com','/jobs/view/4021877','applied'],
   ['q1','Tailspin','Full Stack Engineer','www.linkedin.example.com','/jobs/view/4019332','question'],
   ['q2','Adatum','Web Developer','boards.example.com','/adatum/roles/web-developer-7731','closed'],
   ['q3','Proseware','UI Engineer','jobs.example.com','/proseware/2210','applied']].forEach(function(r, i){
    var j = push(makeJob({id:r[0], company:r[1], title:r[2], kind:'queued', host:r[3], path:r[4], outcome:r[5], day:0, min:h('10:21') - i}));
  });
  var tr = push(job({id:'trouble', company:'Relecloud', title:'Platform Engineer', kind:'trouble', day:0, min:h('10:02')}));
  tr.retryAt = '14:00';
  [['r1','www.linkedin.example.com','/jobs/view/4030021','Contoso','Platform Engineer', 0, false, 'Best match'],
   ['r2','www.linkedin.example.com','/jobs/view/4029984','Litware','Software Engineer', 0, true, 'Best match'],
   ['r3','boards.example.com','/wingtip/openings/senior-frontend-engineer-design-systems-and-developer-experience-88412','Wingtip','Senior Frontend Engineer, Design Systems and Developer Experience (Payments Platform)', 1, false, 'General'],
   ['r4','careers.example.com','/lamna/job?id=R-20931','Lamna Healthcare','Product Engineer', 2, true, 'Product engineering']].forEach(function(r, i){
    push(makeJob({id:r[0], kind:'ready', host:r[1], path:r[2], company:r[3], title:r[4], day:r[5], min:h('10:05') - i, review:r[6], resume:r[7], outcome:'applied'}));
  });
  var p = push(job({id:'stopped', company:'Margie’s Travel', title:'Frontend Engineer', kind:'stopped', day:2, min:h('12:30')}));
  p.stoppedPage = 2;

  /* done, with every way a job can end */
  var t = push(job({id:'tries', company:'Alpine Ski House', title:'Product Engineer', kind:'applied', day:0, min:h('9:05')}));
  t.attempts = [
    attempt(t, {say:'The date field would not take a date, so I stopped', day:1, min:h('17:40'), sec:51, usd:0.08, result:'Stuck: the date field would not take a date', tone:'bad', stop:'form1', done:2, how:{press:false}, last:'The date field rejected 15 Feb 2027 in two formats'}),
    attempt(t, {say:'Your profile has no expected salary, so I stopped to ask you', day:1, min:h('17:42'), sec:90, usd:0.19, result:'Stopped to ask you 1 question', tone:'wait', stop:'form3', done:1, how:{page:'question', fill:1, press:false}, last:'Asked: what salary do you expect?'}),
    attempt(t, {day:0, min:h('9:05'), sec:104, usd:0.22})];
  heard_(push(job({id:'applied', company:'Northwind', title:'UI Engineer', kind:'applied', day:1, min:h('15:20')})), 'interview', 'Interview Tue 29 Dec, 15:00', 'We would like to talk with you on Tue 29 Dec at 15:00.');
  var ak = push(job({id:'asks', company:'Fabrikam', title:'Web Engineer', kind:'applied', day:0, min:h('8:40')}));
  heard_(ak, 'asks', 'Take the HackerRank test by Wed 30 Dec', 'Please complete the HackerRank test by Wed 30 Dec.');
  ak.messages = [
    {who:'you', text:'What did you send?', at:'09:05', ts:h('9:05')},
    {who:'agent', text:'Your product resume and 13 answers. You told them 18 lakh a year and 30 days notice.', at:'09:05', ts:h('9:05')},
    {who:'you', text:'Is the test timed?', at:'09:50', ts:h('9:50'), aboutMail:true},
    {who:'agent', text:'Their mail does not say. It only asks you to complete it by Wed 30 Dec.', at:'09:50', ts:h('9:50'), aboutMail:true}];
  heard_(push(job({id:'offer', company:'Coho Winery', title:'Software Engineer', kind:'applied', day:2, min:h('10:15')})), 'asks', 'Answer their offer by Thu 31 Dec', 'We are glad to offer you the role, please reply by Thu 31 Dec.');
  heard_(push(job({id:'rejected', company:'Tailspin', title:'Mobile Engineer', kind:'applied', day:3, min:h('11:00')})), 'rejected', 'Rejected after 2 days: “We will not be moving forward”', 'We will not be moving forward with your application.', 2);
  heard_(push(job({id:'received', company:'Adatum', title:'UI Engineer', kind:'applied', day:1, min:h('12:10')})), 'received', 'Their mail: “Your application is with our team”', 'Your application is with our team.');
  /* a mail that could mean several jobs at one company */
  var mb = push(job({id:'maybe', company:'Graphic Design Institute', title:'Frontend Engineer', kind:'applied', day:0, min:h('8:10')}));
  heard_(push(job({company:'Graphic Design Institute', title:'Design Engineer', kind:'applied', day:6, min:h('14:00')})), 'rejected', 'Rejected after 3 days: “We will not be moving forward”', 'We will not be moving forward with your application.', 3);
  heard_(push(job({company:'Graphic Design Institute', title:'Web Developer', kind:'applied', day:5, min:h('11:00')})), 'received', 'Their mail: “We have your application”', 'We have your application.');
  mb.mails = [mailFrom(mb, 'We have your application', 'Thank you, we have your application.', 0, mb.min + 2)];
  mb.maybe = {mail:mailFrom(mb, 'About your application', 'After reading it, we have decided not to take your application further.', 0, h('10:05')),
    why:'The mail names no job. Of your 3 applications there, only this one has had no answer.',
    reply:{t:'rejected', line:'Rejected: “We will not take your application further”'}, line:'A mail from them is probably about this job'};
  /* the same doubt, but this mail asks for something by a day */
  var mc = push(job({id:'maybe2', company:'Southridge Video', title:'Backend Engineer', kind:'applied', day:4, min:h('14:20')}));
  push(job({id:'other2', company:'Southridge Video', title:'Platform Engineer', kind:'applied', day:4, min:h('14:05')}));
  mc.maybe = {mail:mailFrom(mc, 'Choose a time to talk', 'Please choose a time for a first call by Tue 29 Dec.', 4, h('9:40')),
    why:'The mail names no job. It speaks of server work, and you sent 2 applications there on one day.',
    reply:{t:'asks', line:'Choose a time for a call by Tue 29 Dec'}, line:'Probably for this job: choose a call time by Tue 29 Dec'};
  /* sent a month ago and nothing since */
  push(job({id:'silent', company:'Wide World Importers', title:'Product Engineer', kind:'applied', day:31, min:h('11:20')}));
  var cl = push(job({id:'closed', company:'Proseware', title:'Mobile Engineer', kind:'closed', day:0, min:h('9:31')}));
  cl.quote = 'This position has been filled';
  var ru = push(job({id:'ruled', company:'Contoso', title:'Staff Engineer', kind:'ruled', day:1, min:h('11:02')}));
  ru.quote = '8+ years of experience required'; ru.limitText = 'your limit is 3'; ru.facts.exp = '8+ years';
  if(ru.fit) ru.fit[0] = {req:'8 years or more building web applications', level:'missing', why:'Your resume shows 3 years.'};
  var first = push(job({company:'Wingtip', title:'Data Engineer', kind:'applied', day:12, min:h('15:30')}));
  var du = push(job({id:'duplicate', company:'Wingtip', title:'Data Engineer II', kind:'duplicate', day:0, min:h('9:56')}));
  du.same = first.id;
  push(job({id:'already', company:'Fourth Coffee', title:'Web Developer', kind:'already', day:2, min:h('16:45')})).quote = 'You have already applied for this job';
  push(job({id:'limit', company:'VanArsdel', title:'Full Stack Engineer', kind:'limit', day:3, min:h('10:30')})).quote = 'You have reached the limit of 3 applications in 30 days';

  /* five weeks of the rest: uneven, some days empty, one with 40 */
  var PER = [3,8,6,9,0,1,7,3,9,40,6,0,0,5,8,2,6,6,1,0,5,4,3,7,7,0,0,5,6,4,8,3];
  var COS = ['Northwind','Fabrikam','Contoso','Litware','Tailspin','Adatum','Proseware','Wingtip','Trey Research','Coho Winery','Blue Yonder','Fourth Coffee','Lamna Healthcare','Alpine Ski House','Margie’s Travel','Wide World Importers','Woodgrove Bank','Graphic Design Institute','Humongous Insurance','Lucerne Publishing','Relecloud','Southridge Video','VanArsdel','Bellows College','Tasman Traders','Munson’s Pickles','Nod Publishers','First Up Consultants','Best For You Organics','Liberty Delightful Bakery'];
  var TS = ['Frontend Engineer','Backend Engineer','Full Stack Engineer','Product Engineer','Data Engineer','UI Engineer','Platform Engineer','Software Engineer II','Web Developer','Mobile Engineer','Design Engineer','Software Engineer'];
  var ADJ = ['Amber','Cedar','Cobalt','Ember','Fern','Harbor','Indigo','Juniper','Kestrel','Lumen','Maple','Nimbus','Onyx','Pebble','Quartz','Rowan','Slate','Tundra','Willow'];
  var NOUN = ['Labs','Systems','Works','Studio','Health','Logistics','Analytics','Energy'];
  var k = 0;
  PER.forEach(function(count, off){
    for(var i = 0; i < count; i++, k++){
      /* a few companies with several jobs, most with one */
      var company = k % 4 === 0 ? COS[(k / 4) % 8] : ADJ[k % ADJ.length] + ' ' + NOUN[(k + Math.floor(k / ADJ.length)) % NOUN.length];
      var o = {company:company, title:TS[(k * 5 + Math.floor(k / 12)) % TS.length], day:off, min:off === 0 ? 540 - i * 17 : 1140 - i * 13, added:-k, tries:k % 3 === 1 ? 2 + (k % 9 === 1 ? 1 : 0) : 1, kind:'applied'};
      if(k % 9 === 2) o.kind = k % 2 ? 'closed' : 'ruled';
      if(k % 18 === 6) o.kind = ['closed','already','limit','closed','ruled'][k % 5];
      var j = push(job(o));
      if(o.kind === 'closed') j.quote = k % 2 ? 'This position has been filled' : 'This role is no longer accepting applications';
      if(o.kind === 'ruled'){ if(k % 2){ j.quote = '8+ years of experience required'; j.limitText = 'your limit is 3'; j.facts.exp = '8+ years'; } else { j.quote = 'Open to 2026 graduates only'; j.limitText = 'you graduated in 2025'; } }
      if(o.kind === 'already') j.quote = 'You have already applied for this job';
      if(o.kind === 'limit') j.quote = 'You have reached the limit of 3 applications in 30 days';
      if(o.kind === 'applied'){
        if(k % 23 === 11){ j.byWord = true; j.sent.words = ''; j.sent.ref = ''; }
        else if(k % 19 === 8){ j.byMail = true; j.sent.ref = ''; }
        var later = Math.min(off, 3 + k % 5);
        if(off < 10 && k % 29 === 7) heard_(j, 'interview', 'Interview Mon 28 Dec, 11:30', 'We would like to talk with you on Mon 28 Dec at 11:30.');
        else if(off < 10 && k % 17 === 5) heard_(j, 'asks', 'Take the HackerRank test by Mon 28 Dec', 'Please complete the HackerRank test by Mon 28 Dec.');
        else if(k % 13 === 4 && later) heard_(j, 'rejected', 'Rejected after ' + later + (later === 1 ? ' day' : ' days') + ': “We will not be moving forward”', 'We will not be moving forward with your application.', later);
        else if(k % 11 === 3) heard_(j, 'received', 'Their mail: “We have your application and are reading it”', 'We have your application and are reading it.');
      }
    }
  });
  return L;
}
function sampleMails(){
  return [
    {id:'m2', from:'Priya Nair', address:'priya@example.com', subject:'Saturday lunch', at:'09:15', unread:true, body:['Are you still on for Saturday? The place by the river has a table at one.','Priya']},
    {id:'m3', from:'Litware accounts', address:'no-reply@litware.example.com', subject:'Your verification code', at:'09:12', unread:false, body:['Your code is 482 913. It works for 20 minutes.']},
    {id:'m4', from:'Northwind Careers', address:'careers@northwind.example.com', subject:'We have your application', at:'22 Dec', unread:false, body:['Thank you for applying for UI Engineer.','Northwind']},
    {id:'m5', from:'Fourth Coffee', address:'hello@fourthcoffee.example.com', subject:'Your order is on its way', at:'21 Dec', unread:false, body:['Two bags of beans should reach you on Thursday.']}
  ];
}
