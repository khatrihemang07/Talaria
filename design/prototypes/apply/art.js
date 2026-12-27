'use strict';
/* Invented web pages, drawn as they look while being filled. A website keeps its own colours in both themes. */
function esc(s){ return String(s).replace(/&/g,'&amp;').replace(/</g,'&lt;').replace(/>/g,'&gt;').replace(/"/g,'&quot;'); }
function cut(s, n){ return s.length > n ? s.slice(0, n - 1) + '…' : s; }
function T(x, y, s, size, fill, weight, extra){ return '<text x="' + x + '" y="' + y + '" font-size="' + (size || 13) + '" fill="' + (fill || '#222') + '" font-weight="' + (weight || 450) + '" ' + (extra || '') + '>' + esc(s) + '</text>'; }
function R(x, y, w, h, fill, r, stroke, sw){ return '<rect x="' + x + '" y="' + y + '" width="' + w + '" height="' + h + '" rx="' + (r || 0) + '" fill="' + fill + '"' + (stroke ? ' stroke="' + stroke + '" stroke-width="' + (sw || 1) + '"' : '') + '/>'; }
function wrap(s, n){ var w = s.split(' '), out = [''], i; for(i = 0; i < w.length; i++){ var l = out[out.length - 1]; if((l + ' ' + w[i]).length > n && l) out.push(w[i]); else out[out.length - 1] = l ? l + ' ' + w[i] : w[i]; } return out; }
var BRAND = ['#1f5f8b','#7a3e63','#8a4b23','#2d6a5a','#4b4f9a','#8b2f3a'];
function brand(name){ var n = 0; for(var i = 0; i < name.length; i++) n += name.charCodeAt(i); return BRAND[n % BRAND.length]; }

function box(x, y, w, label, value, on, opt){
  var out = T(x, y, label, 12, '#444', 600) + R(x, y + 6, w, 28, opt === 'bad' ? '#fff3f1' : '#fff', 5, on ? '#1668d9' : opt === 'bad' ? '#c02a1c' : '#b8bcc4', on || opt === 'bad' ? 2.5 : 1);
  if(value) out += T(x + 9, y + 25, cut(value, Math.floor(w / 7.2)), 13, '#111');
  if(opt === 'sel') out += '<path d="M' + (x + w - 18) + ' ' + (y + 18) + 'l5 5 5-5" fill="none" stroke="#555" stroke-width="1.6"/>';
  if(on && value) out += '<path d="M' + (x + 10 + Math.min(w - 24, value.length * 6.6)) + ' ' + (y + 12) + 'v16" stroke="#1668d9" stroke-width="1.5"/>';
  return out;
}
function button(x, y, w, label, color, pressed){
  return (pressed ? R(x - 5, y - 5, w + 10, 44, 'none', 10, '#1668d9', 2.5) : '') + R(x, y, w, 34, color, 7) + T(x + w / 2, y + 22, label, 13, '#fff', 650, 'text-anchor="middle"') +
    (pressed ? '<path d="M' + (x + w - 18) + ' ' + (y + 24) + 'l0 18 5-5 4 8 4-2-4-8 7 0z" fill="#111" stroke="#fff" stroke-width="1.2"/>' : '');
}
function head(j, n){
  var c = brand(j.company), out = R(0, 34, 640, 46, c) + T(24, 63, cut(j.company, 34), 17, '#fff', 700) + T(616, 62, 'Careers', 12, '#fff', 550, 'text-anchor="end"');
  if(n){
    out += T(24, 106, cut(j.title, 58), 14, '#222', 650);
    ['Your details','Experience','Questions'].forEach(function(s, i){
      var x = 24 + i * 132; out += R(x, 116, 124, 4, i < n ? c : '#dfe1e6', 2) + T(x, 134, (i + 1) + '. ' + s, 12, i === n - 1 ? '#111' : '#6a6e76', i === n - 1 ? 700 : 450);
    });
    out += T(616, 106, 'Page ' + n + ' of 3', 12, '#555', 550, 'text-anchor="end"');
  }
  return out;
}
/* o: {page, fill (number of boxes filled), upload, press, hl, reply} */
function pageArt(j, o){
  o = o || {page:'board'};
  var p = o.page, c = brand(j.company || 'x'), f = o.fill == null ? 99 : o.fill, out = R(0, 0, 640, 400, '#fff');
  var host = p === 'board' ? 'www.linkedin.example.com' : p === 'company' || p === 'closed' ? 'careers.' + slug(j.company).split('-')[0] + '.example.com' : slug(j.company).split('-')[0] + '.' + slug(siteOf(j)).replace('company-site', 'apply') + '.example.com';
  var V = [ME.first, ME.last, ME.email, ME.phone, ME.city];
  function val(i){ return i < f ? V[i] : ''; }
  if(p === 'blank'){ out += T(320, 210, 'Opening the page', 15, '#666', 550, 'text-anchor="middle"'); host = j.host; }
  else if(p === 'board'){
    out += R(0, 34, 640, 366, '#f1f2f4') + R(0, 34, 640, 40, '#fff') + T(24, 60, 'Jobboard', 16, '#1668d9', 700) + T(130, 59, 'Jobs', 12, '#333', 650) + T(172, 59, 'People', 12, '#666') + T(232, 59, 'Messages', 12, '#666');
    out += R(20, 88, 600, 300, '#fff', 10, '#dcdee3') + R(40, 108, 44, 44, c, 8) + T(62, 137, j.company.charAt(0), 20, '#fff', 700, 'text-anchor="middle"');
    out += T(98, 126, cut(j.title, 48), 18, '#111', 700) + T(98, 148, cut(j.company, 40) + ' · ' + (j.place || 'Pune') + ' · Posted 6 days ago', 12, '#555');
    out += button(40, 170, 120, 'Apply', '#1668d9', o.press) + R(174, 170, 92, 34, '#fff', 7, '#1668d9') + T(220, 192, 'Save', 13, '#1668d9', 650, 'text-anchor="middle"');
    out += T(40, 238, 'About the job', 14, '#111', 700);
    wrap('We are looking for someone who likes building screens people use every day. You will work with design and support, ship small changes often and look after what you ship.', 88).forEach(function(l, i){ out += T(40, 262 + i * 19, l, 12.5, '#333'); });
    ['2 years or more building web applications','Strong TypeScript and React','Comfortable with REST APIs'].forEach(function(l, i){ out += '<circle cx="45" cy="' + (324 + i * 19) + '" r="2.5" fill="#333"/>' + T(56, 328 + i * 19, l, 12.5, '#333'); });
  } else if(p === 'choose'){
    out += head(j, 0) + T(24, 118, 'Two openings match this posting', 18, '#111', 700) + T(24, 142, 'Choose the one you are applying for.', 13, '#555');
    ['Pune','Remote'].forEach(function(x, i){ out += R(24, 164 + i * 86, 592, 72, '#fff', 8, '#b8bcc4') + T(44, 196 + i * 86, cut(j.title, 48) + ', ' + x, 14, '#111', 650) + T(44, 218 + i * 86, 'Full time · Engineering', 12.5, '#555') + button(500, 183 + i * 86, 96, 'Apply', c); });
  } else if(p === 'captcha'){
    out += head(j, 3) + T(24, 176, 'Before you send, show that you are a person', 16, '#111', 700) + R(24, 196, 340, 74, '#fafbfc', 8, '#b8bcc4') + R(44, 218, 28, 28, '#fff', 5, '#6a6e76', 2) + T(90, 237, 'I am not a robot', 14, '#222') + button(430, 356, 186, 'Submit application', c, false);
  } else if(p === 'company' || p === 'closed'){
    out += head(j, 0) + R(0, 80, 640, 74, '#f6f4ef') + T(24, 114, cut(j.title, 52), 19, '#111', 700) + T(24, 137, (j.place || 'Pune') + ' · Full time · Engineering', 12.5, '#555');
    if(p === 'closed'){
      out += R(24, 176, 592, 62, '#fff3f1', 8, '#c02a1c') + T(44, 204, cut(j.quote || 'This role is no longer accepting applications', 60) + '.', 15, '#8f1d12', 700) + T(44, 225, 'Thank you for your interest. See our other openings.', 12.5, '#333');
      out += T(24, 272, 'Other openings', 14, '#111', 700) + T(24, 298, 'Support Engineer, Pune', 13, c, 600) + T(24, 320, 'Account Manager, Mumbai', 13, c, 600);
    } else {
      out += T(24, 184, 'What you will do', 14, '#111', 700);
      ['Build new parts of the web product from sketch to release','Keep shared components tidy and documented','Work with design and support on what to fix first'].forEach(function(l, i){ out += '<circle cx="29" cy="' + (204 + i * 21) + '" r="2.5" fill="#333"/>' + T(40, 208 + i * 21, l, 13, '#333'); });
      out += T(24, 286, 'What you bring', 14, '#111', 700) + T(24, 309, '2 to 4 years with TypeScript and React, and tests for what you ship.', 13, '#333') + button(24, 336, 170, 'Apply for this job', c, o.press);
    }
  } else if(p === 'form1'){
    out += head(j, 1) + box(24, 160, 286, 'First name', val(0), f === 1) + box(330, 160, 286, 'Last name', val(1), f === 2) + box(24, 214, 286, 'Email', val(2), f === 3) + box(330, 214, 286, 'Phone', val(3), f === 4) + box(24, 268, 286, 'City', val(4), f === 5);
    out += T(24, 326, 'Resume', 12, '#444', 600) + R(24, 332, 440, 48, o.upload ? '#eef7f1' : '#fafbfc', 7, o.upload ? '#2d7a4f' : '#b8bcc4', o.upload ? 2 : 1);
    out += o.upload ? '<path d="M40 356l6 6 11-12" fill="none" stroke="#2d7a4f" stroke-width="2.5"/>' + T(66, 361, resumeFile(j) + ' uploaded', 13, '#14532d', 650) : T(244, 361, 'Drop your resume here, or choose a file', 12.5, '#555', 450, 'text-anchor="middle"');
    out += button(506, 340, 110, 'Next', c, o.press);
  } else if(p === 'form2'){
    out += head(j, 2) + box(24, 164, 286, 'Current company', f > 0 ? 'Adatum' : '', f === 1) + box(330, 164, 286, 'Years of experience', f > 1 ? '3' : '', f === 2);
    out += box(24, 222, 286, 'Notice period', f > 2 ? (o.notice || '30 days') : '', f === 3, 'sel') + box(330, 222, 286, 'Current role', f > 0 ? 'Software Engineer' : '');
    if(o.badDate) out += box(330, 280, 286, 'Start date', '15 Feb 2027', false, 'bad') + T(330, 330, 'Enter a valid date', 12, '#c02a1c', 600);
    out += T(24, 292, 'Are you allowed to work in India?', 12, '#444', 600);
    ['Yes','No'].forEach(function(l, i){ var x = 34 + i * 72; out += '<circle cx="' + x + '" cy="312" r="8" fill="#fff" stroke="' + (f > 3 && !i ? '#1668d9' : '#9aa0aa') + '" stroke-width="1.6"/>' + (f > 3 && !i ? '<circle cx="' + x + '" cy="312" r="4.5" fill="#1668d9"/>' : '') + T(x + 16, 317, l, 13); });
    out += button(506, 340, 110, 'Next', c, o.press);
  } else if(p === 'form3' || p === 'question'){
    out += head(j, 3) + T(24, 162, 'Why do you want to work at ' + cut(j.company, 36) + '?', 12, '#444', 600) + R(24, 168, 592, 72, '#fff', 5, f === 1 ? '#1668d9' : '#b8bcc4', f === 1 ? 2.5 : 1);
    if(f > 0) wrap('I have spent three years building tools that small teams use all day. ' + j.company + ' does that for businesses with no one to build it for them, and I would like to help.', 90).slice(0, 3).forEach(function(l, i){ out += T(34, 188 + i * 19, l, 12.5, '#111'); });
    out += box(24, 262, 286, 'Expected salary', p === 'question' ? '' : f > 1 ? '18 lakh a year' : '', f === 2, p === 'question' ? 'bad' : '');
    if(p === 'question') out += T(24, 312, 'This field is required', 12, '#c02a1c', 600);
    out += box(330, 262, 286, 'How did you hear about us?', f > 2 ? 'LinkedIn' : '', f === 3, 'sel');
    out += R(24, 334, 16, 16, f > 3 ? '#1668d9' : '#fff', 3, '#8b919c') + (f > 3 ? '<path d="M27 342l4 4 7-8" fill="none" stroke="#fff" stroke-width="2"/>' : '') + T(48, 347, 'The details above are correct', 12.5);
    out += button(430, 356, 186, 'Submit application', c, o.press);
  } else if(p === 'spinner'){
    out += head(j, 3) + '<circle cx="320" cy="220" r="26" fill="none" stroke="#dfe1e6" stroke-width="6"/><path d="M320 194a26 26 0 0 1 26 26" fill="none" stroke="' + c + '" stroke-width="6"/>' + T(320, 282, 'Submitting your application', 14, '#333', 600, 'text-anchor="middle"');
  } else if(p === 'confirm'){
    out += head(j, 0) + '<circle cx="320" cy="150" r="34" fill="#e3f2e9"/><path d="M305 150l11 11 20-22" fill="none" stroke="#1d6b42" stroke-width="4"/>';
    out += T(320, 222, 'Thank you for applying.', 22, '#111', 700, 'text-anchor="middle"') + T(320, 250, 'We have received your application for ' + cut(j.title, 40) + '.', 13, '#333', 450, 'text-anchor="middle"') + T(320, 276, 'Reference APP-' + (52000 + j.seq * 113 % 40000), 13, '#555', 600, 'text-anchor="middle"');
  } else if(p === 'codepage'){
    out += head(j, 0) + T(320, 140, 'Check your email', 20, '#111', 700, 'text-anchor="middle"') + T(320, 166, 'We sent a 6 digit code to ' + ME.email + '.', 13, '#333', 450, 'text-anchor="middle"');
    for(var i = 0; i < 6; i++) out += R(176 + i * 49, 192, 42, 52, '#fff', 7, '#9aa0aa') + (o.reply ? T(197 + i * 49, 226, '482913'.charAt(i), 20, '#111', 600, 'text-anchor="middle"') : '');
    out += button(250, 272, 140, 'Verify', c, o.press);
  }
  out += R(0, 0, 640, 34, '#e7e8eb') + '<circle cx="16" cy="17" r="5" fill="#c3c6cc"/><circle cx="32" cy="17" r="5" fill="#c3c6cc"/><circle cx="48" cy="17" r="5" fill="#c3c6cc"/>' + R(68, 7, 500, 20, '#fff', 10) + T(80, 21, host, 12, '#444');
  return '<svg class="pageart" viewBox="0 0 640 400" preserveAspectRatio="xMidYMin slice" role="img" aria-label="' + esc('Picture of the page: ' + pageName(p)) + '">' + out + '</svg>';
}
function pageName(p){ return {blank:'opening', board:'the job posting', company:'the company’s posting', closed:'the role is closed', form1:'your details', form2:'experience', form3:'questions', question:'a required question', spinner:'submitting', confirm:'the confirmation', codepage:'a code is asked for', captcha:'a captcha', choose:'two openings'}[p] || 'page'; }
