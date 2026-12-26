/* ---------- companion link prototype: runs inside the approved reference (see build.py) ---------- */
var ROLE = params.get('role') || 'mac', REMOTE = ROLE !== 'mac';
var L = {devices:[], code:null, target:'phone', reach:'ok', why:'', lost:'none', mismatch:false, removed:false, browser:false, ts:'ready', sandbox:false,
  opt:{add:'dialog', connect:'steps', down:'banner', device:'row', module:'copy'}};
var MACNAME = 'Sam’s MacBook', ME = {phone:'Sam’s phone', ipad:'Sam’s iPad'}[ROLE];
function send(type, data){ window.parent.postMessage({talaria:true, type:type, data:data || {}, role:ROLE}, '*'); }
function paired(){ return L.devices.some(function(d){ return d.id === ROLE; }); }
function down(){ return REMOTE && paired() && L.reach !== 'ok'; }
function own(){ return ROLE === 'phone' && L.sandbox && !paired(); }

P.device = '<rect x="7" y="3" width="10" height="18" rx="2.5"/><path d="M11 18h2"/>';
P.ipad = '<rect x="4.5" y="3" width="15" height="18" rx="2.5"/><path d="M11 18h2"/>';
P.mac = '<rect x="5" y="5" width="14" height="10" rx="1.5"/><path d="M2.5 18.5h19"/>';
P.scan = '<path d="M4 8V5.5A1.5 1.5 0 0 1 5.5 4H8M16 4h2.5A1.5 1.5 0 0 1 20 5.5V8M20 16v2.5a1.5 1.5 0 0 1-1.5 1.5H16M8 20H5.5A1.5 1.5 0 0 1 4 18.5V16M7 12h10"/>';

/* a stand-in picture of a QR code: right look and density, not scannable */
function qr(){
  var n = 33, r = rng(4711 + (L.code ? L.code.turn : 0)), out = '';
  function eye(x, y){ return (x < 8 && y < 8) || (x > n - 9 && y < 8) || (x < 8 && y > n - 9); }
  for(var y = 0; y < n; y++) for(var x = 0; x < n; x++) if(!eye(x, y) && r() > .52) out += 'M' + x + ' ' + y + 'h1v1h-1z';
  [[0,0],[n-7,0],[0,n-7]].forEach(function(p){ var x = p[0], y = p[1]; out += 'M' + x + ' ' + y + 'h7v7h-7zM' + (x+1) + ' ' + (y+1) + 'v5h5v-5zM' + (x+2) + ' ' + (y+2) + 'h3v3h-3z'; });
  var s = h('div.qr', {role:'img', 'aria-label':'Pairing code to scan'});
  s.innerHTML = '<svg viewBox="-3 -3 39 39" shape-rendering="crispEdges"><path d="' + out + '"/></svg>';
  return s;
}
function leftText(){ var s = Math.max(0, L.code.left); return s ? 'Works for ' + Math.floor(s / 60) + ':' + ('0' + s % 60).slice(-2) : 'This code has run out.'; }

/* ---------- adding a device, on the Mac (or any paired device) ---------- */
var addLayer = null;
function targetSeg(){
  return seg('Device', ['Android phone','iPad or browser'], L.target === 'phone' ? 'Android phone' : 'iPad or browser', function(v){ send('code', {target:v === 'Android phone' ? 'phone' : 'ipad'}); });
}
function tsProblem(){
  if(!L.browser) return ['Browser access is off', 'Turn it on to use Talaria in a browser. Talaria then gets its own private address on your Tailscale network.', 'Turn on', function(){ send('set', {browser:true}); }];
  return {missing:['Needs Tailscale', 'Tailscale is not installed on this Mac. Install it here and on the iPad, signed in to the same account.', 'Get Tailscale'],
    signedout:['Needs Tailscale', 'Tailscale is installed but signed out on this Mac. Open it and sign in.', 'Open Tailscale'],
    nocert:['Needs HTTPS certificates', 'Tailscale is ready, but certificates are off for your network. Turn them on in Tailscale’s DNS settings.', 'Open Tailscale settings']}[L.ts];
}
function codeBody(){
  if(L.target === 'ipad'){
    var p = tsProblem();
    if(p) return h('div.codebox.need', null, h('b', {text:p[0]}), h('p.sub', {text:p[1]}), h('div.actions', null, btn(p[2], p[3] || function(){ send('set', {ts:'ready'}); }, '.primary')));
  }
  if(!L.code) return h('div.codebox', null, h('p.sub', {text:'Preparing a code'}));
  var over = L.code.left <= 0;
  if(over) return h('div.codebox.need', null, h('b', {text:'This code has run out'}), h('p.sub', {text:'Codes work once, for two minutes.'}), h('div.actions', null, btn('New code', function(){ send('code', {target:L.target}); }, '.primary')));
  var phone = L.target === 'phone';
  return h('div.codebox', null, qr(), h('div.codetext', null,
    h('p', {text:phone ? 'Open Talaria on the phone, choose Scan, and point it at this code.' : 'Point the iPad’s camera at this code and tap the link. Tailscale must be on.'}),
    h('div', null, h('span.label', {text:phone ? 'Cannot scan? Type these on the phone' : 'Cannot scan? Open this address and type the code'}),
      h('dl.dl', null, h('dt', {text:'Address'}), h('dd.sel', {text:phone ? 'sams-macbook.local' : 'https://sams-macbook.example.ts.net'}), h('dt', {text:'Code'}), h('dd.sel.big', {text:L.code.digits}))),
    h('p.sub', {'data-left':'', text:leftText()})));
}
function addBody(){ return [targetSeg(), codeBody()]; }
function addDevice(){
  send('code', {target:L.target});
  if(L.opt.add === 'pane'){ S.settings = 'add'; drawSettings(); return; }
  if(addLayer) return;
  addLayer = openLayer('confirm', 'Add a device', function(){ addLayer = null; send('uncode'); });
  addLayer.node.classList.add('adddlg'); drawAdd();
}
function drawAdd(){
  if(!addLayer) return;
  var n = clear(addLayer.node);
  add(n, [h('h2', {text:'Add a device'}), addBody(), h('p.sub', {text:'A paired device can do everything this Mac can, until you remove it.'}), h('div.actions', null, h('button.btn', {text:'Cancel', onclick:function(){ closeLayer(addLayer); }}))]);
  if(!n.contains(document.activeElement)) n.focus({preventScroll:true});
}

/* ---------- Settings, Devices ---------- */
CORE = CORE.filter(function(c){ return c[0] !== 'engine'; });
CORE.splice(3, 0, ['engine','Engine'], ['devices','Devices']);
SETTINGS = SETTINGS.filter(function(s){ return s[1] !== 'Allow companions'; }).concat([['devices','Add a device'],['devices','Browser access']]);
var paneName0 = paneName;
paneName = function(p){ return p === 'add' ? 'Add a device' : p === 'device' ? (one() ? one().name : 'Device') : paneName0(p); };
var chosen = null;
function one(){ return find(L.devices, chosen); }
function seen(d){ return d.id === ROLE ? 'This device' : d.now ? 'Connected now' : 'Last seen ' + d.seen; }
function removeDevice(d){
  var self = d.id === ROLE;
  confirmBox('Remove ' + d.name + '?', self ? 'This device loses access at once and its saved copy is erased. You can pair it again later.'
    : 'It loses access at once. Its saved copy is erased the next time it tries to connect.', 'Remove', function(){ if(S.settings === 'device') S.settings = 'devices'; send('remove', {id:d.id}); });
}
function deviceRow(d){
  var rm = L.opt.device === 'row' ? h('button.btn.danger', {text:'Remove', 'aria-label':'Remove ' + d.name, disabled:down(), onclick:function(){ removeDevice(d); }}) : h('span.chev', null, icon('chevron'));
  var text = h('span.l', null, h('b', {text:d.name}), h('small', {text:d.kind + '. ' + seen(d)}));
  if(L.opt.device === 'row') return h('div.set.dev', null, h('span.tile.grey', null, icon(d.id === 'ipad' ? 'ipad' : 'device')), text, rm);
  return h('div.set.mrow.dev', null, h('button.mopen', {'data-f':'dev-' + d.id, onclick:function(){ chosen = d.id; S.settings = 'device'; drawSettings(); }}, h('span.tile.grey', null, icon(d.id === 'ipad' ? 'ipad' : 'device')), text, rm));
}
panes.engine = function(){ return group(null,
  row('Engine', MACNAME + ' holds your data and does the work. ' + (down() ? 'Not answering.' : 'Ready.'), null, false, true),
  row('Version', '0.1.0', null, false, true)); };
panes.devices = function(){
  if(REMOTE && !paired()) return [group(null, h('div.set.dev', null, h('span.tile.grey', null, icon('device')), h('span.l', null, h('b', {text:'This phone'}), h('small', {text:L.sandbox ? 'Using its own sample data.' : 'Not connected to a Mac.'})))),
    group(null, row('Your Mac', L.sandbox ? 'Use the Sandbox on your Mac instead of this phone’s samples.' : 'Your data and the work stay on the Mac.', btn('Connect', function(){ closeSettings(); connecting = true; render(); }), false, true))];
  var ts = tsProblem();
  return [down() && h('p.sub', {role:'status', text:'Changes are off until your Mac answers.'}),
    group(null, h('div.set.dev', null, h('span.tile.grey', null, icon('mac')), h('span.l', null, h('b', {text:MACNAME}), h('small', {text:'The engine. ' + (down() ? 'Not answering.' : REMOTE ? 'Connected over ' + (L.target === 'ipad' && ROLE === 'ipad' ? 'Tailscale' : 'Wi-Fi') + '.' : 'This device.')}))),
      L.devices.map(deviceRow)),
    group(null, h('div.set', {'data-set':'Add a device'}, h('span.l', null, h('b', {text:L.devices.length ? 'Add another device' : 'Use Talaria on your phone or iPad'}), h('small', {text:'Devices see and change what is on this Mac while it is awake.'})),
      btn('Add a device', addDevice, L.devices.length ? '' : '.primary', {disabled:down()}))),
    group(null, row('Browser access', !L.browser ? 'For an iPad or another computer. Needs Tailscale.' : ts ? ts[1] : 'Private address on your Tailscale network: sams-macbook.example.ts.net',
      h('button.switch', {role:'switch', 'aria-checked':String(L.browser), 'aria-label':'Browser access', disabled:down(), 'data-f':'browser', onclick:function(){ send('set', {browser:!L.browser}); }}), false, true))];
};
panes.add = function(){ return [addBody(), h('p.sub', {text:'A paired device can do everything this Mac can, until you remove it.'})]; };
panes.device = function(){
  var d = one(); if(!d) return h('p.sub', {text:'This device was removed.'});
  return [group(null, row('Name', null, h('input.field', {'aria-label':'Name', value:d.name, style:'width:200px', onchange:function(e){ send('rename', {id:d.id, name:e.target.value}); }}), false, true), row('Kind', d.kind, null, false, true), row('Seen', seen(d), null, false, true), row('Paired', 'Today, 10:20', null, false, true)),
    group(null, row('Remove this device', 'It loses access at once.', h('button.btn.danger', {text:'Remove', onclick:function(){ removeDevice(d); }}), false, true))];
};
var drawSettings0 = drawSettings;
drawSettings = function(f){
  drawSettings0(f);
  if(layer.settings && (S.settings === 'add' || S.settings === 'device')){
    var n = layer.settings.node, b = n.querySelector('[data-f="back"]'), to = function(){ if(S.settings === 'add') send('uncode'); S.settings = 'devices'; drawSettings(); };
    if(b){ var c = b.cloneNode(true); c.onclick = to; c.setAttribute('aria-label', 'Back to Devices'); b.replaceWith(c); }
    else n.querySelector('.shead').prepend(h('button.ibtn', {'aria-label':'Back to Devices', onclick:to, style:'margin-left:-12px'}, icon('back')));
  }
  if(layer.settings && down()) by('.sbody .switch, .sbody select, .sbody input, .sbody textarea, .sbody .btn', layer.settings.node).forEach(function(x){ if(!x.closest('[data-set="Theme"]')) x.disabled = true; });
};

/* ---------- connecting, on the phone or iPad ---------- */
var connecting = false, typing2 = false, scanLayer = null, tries = 3, entry = {addr:'', code:''}, connErr = '';
function join(why){ connErr = why || ''; render(); }
function pair(btnEl, what){
  if(btnEl){ btnEl.disabled = true; clear(btnEl); add(btnEl, [h('span.spin'), 'Connecting']); }
  setTimeout(function(){ connecting = typing2 = false; connErr = ''; send('pair', {id:ROLE, how:what}); }, 900);
}
function scan(){
  scanLayer = openLayer('scan', 'Scan the code', function(){ scanLayer = null; });
  var msg = h('p', {role:'status', text:'Point at the code on your Mac'});
  add(scanLayer.node, [h('div.finder', {'aria-hidden':'true'}), msg, h('button.btn', {text:'Cancel', onclick:function(){ closeLayer(scanLayer); }})]);
  scanLayer.node.focus();
  function look(){
    if(!scanLayer) return;
    if(L.code && L.code.left > 0 && L.target === 'phone'){ closeLayer(scanLayer); connErr = ''; pair(null, 'scan'); toast('Connecting to ' + MACNAME + '.'); }
    else { msg.textContent = L.code && L.target === 'ipad' ? 'That code is for an iPad or browser. Choose Android phone on the Mac.' : 'No code yet. On your Mac: Settings, Devices, Add a device.'; setTimeout(look, 700); }
  }
  setTimeout(look, 1400);
}
function typedForm(noAddr){
  var err = h('div.err', {role:'alert', text:connErr});
  var a = h('input.field', {id:'c-addr', value:entry.addr, autocapitalize:'off', placeholder:'sams-macbook.local', oninput:function(e){ entry.addr = e.target.value; }});
  var c = h('input.field', {id:'c-code', value:entry.code, inputmode:'numeric', placeholder:'8 digits', oninput:function(e){ entry.code = e.target.value; }});
  function go(e){
    var d = entry.code.replace(/[\s-]/g, '');
    if(!noAddr && !entry.addr.trim()){ err.textContent = 'Enter the address shown on your Mac.'; a.focus(); return; }
    if(!/^\d{8}$/.test(d)){ err.textContent = 'The code has 8 digits.'; c.focus(); return; }
    if(!L.code || L.code.left <= 0){ err.textContent = 'That code has run out. Choose New code on your Mac.'; return; }
    if(d !== L.code.digits.replace(' ', '')){
      tries--; if(tries <= 0){ tries = 3; send('burn'); err.textContent = 'Three wrong tries, so that code no longer works. Choose New code on your Mac.'; }
      else err.textContent = 'That is not the code on your Mac. ' + tries + (tries === 1 ? ' try left.' : ' tries left.');
      c.focus(); return; }
    pair(e.currentTarget, 'code');
  }
  return h('div.form', {style:'width:min(100%,360px)'}, !noAddr && h('div', null, h('label.label', {for:'c-addr', text:'Address'}), a), h('div', null, h('label.label', {for:'c-code', text:'Code'}), c), err, h('div.actions', null, btn('Connect', go, '.primary')));
}
function steps(list){ return h('ol.steps', null, list.map(function(t, i){ return h('li', null, h('i', {'aria-hidden':'true', text:String(i + 1)}), h('span', {text:t})); })); }
noEngine = function(){
  var cancel = L.sandbox && ROLE === 'phone' ? btn('Keep using samples', function(){ connecting = false; render(); }, '.plain') : null;
  var gone = L.removed ? h('p', {role:'status', text:'This device was removed from ' + MACNAME + '. Its saved copy has been erased.'}) : null;
  if(ROLE === 'ipad') return h('div.empty', null, h('h2', {text:'Connect to your Mac'}), gone, h('p', {text:'On your Mac, open Talaria, then Settings, Devices, Add a device. Scan the code with the camera, or type its 8 digits here.'}), typedForm(true));
  var mode2 = L.opt.connect, title = h('h2', {text:'Connect to your Mac'});
  var scanBtn = h('button.btn.primary', {onclick:scan}, icon('scan'), 'Scan the code');
  var type = btn(typing2 ? 'Hide typing' : 'Type it instead', function(){ typing2 = !typing2; render(); var f = $('c-addr'); if(f) f.focus(); }, '.plain');
  if(mode2 === 'simple') return h('div.empty', null, title, gone, h('p', {text:'Talaria runs on your Mac, which holds your data and does the work.'}), h('div.actions', null, scanBtn, type, cancel), typing2 && typedForm());
  if(mode2 === 'both') return h('div.empty', null, title, gone, h('p', {text:'On your Mac: Settings, Devices, Add a device.'}), h('div.actions', null, scanBtn, cancel), h('span.label', {text:'Or type what the Mac shows', style:'margin:12px 0 0'}), typedForm());
  return h('div.empty', null, title, gone, h('p', {text:'Talaria runs on your Mac, which holds your data and does the work.'}),
    steps(['Open Talaria on your Mac', 'Go to Settings, then Devices', 'Choose Add a device', 'Scan the code it shows']), h('div.actions', null, scanBtn, type, cancel), typing2 && typedForm());
};

/* ---------- not answering ---------- */
var AGE = '12 min ago';
function whyBody(){ return [h('p', {text:'This device tried ' + (ROLE === 'ipad' ? 'the Tailscale address' : 'Wi-Fi and Tailscale') + '. It cannot tell which of these it is:'}),
  h('ul.facts', null, ['The Mac is asleep. Wake it.', 'Talaria is not open on the Mac.', ROLE === 'ipad' ? 'Tailscale is off on this iPad or the Mac.' : 'You are away from home and Tailscale is off on this phone or the Mac.'].map(function(t){ return h('li', null, h('span', {text:t})); }))]; }
function why(){
  var l = openLayer('confirm', 'Your Mac is not answering');
  add(l.node, [h('h2', {text:'Your Mac is not answering'}), whyBody(), h('div.actions', null, h('button.btn', {text:'Close', onclick:function(){ closeLayer(l); }}), btn('Try again', function(e){ closeLayer(l); retry(); }, '.primary'))]);
  l.node.focus();
}
function retry(){ toast('Trying your Mac.'); send('retry'); }
function downNote(){
  if(L.opt.down === 'card') return h('div.surface.downcard', {role:'status'}, h('h2', {text:'Your Mac is not answering'}), h('p.sub', {text:'You are seeing what was here ' + AGE + '. Changes are off.'}), whyBody(), h('div.actions', null, btn('Try again', retry)));
  if(L.opt.down === 'line') return h('button.downline', {onclick:why}, h('span.dot'), h('span', {text:'Not answering. Seen ' + AGE + '.'}), h('b', {text:'Why?'}));
  return h('div.banner', {role:'status'}, h('span.grow', null, h('b', {text:'Your Mac is not answering.'}), ' Showing what was here ' + AGE + '. Changes are off.'), h('div.actions', null, btn('Try again', retry), btn('Why?', why, '.plain')));
}
var MISS = 'mail';
function missNote(){
  return h('div.banner', {role:'status'}, h('span.grow', null, h('b', {text:'Update Talaria on this phone to use Mail.'}), L.opt.module === 'copy' ? ' Your Mac has a newer version. This is what was here before the update; changes are off.' : ' Your Mac has a newer version. Mail keeps working there, and everything else works here.'));
}
var places0 = places;
places = function(){ return S.engine ? places0() : ['home']; };
var render0 = render;
render = function(){
  S.engine = !REMOTE || (paired() || own()) && !connecting;
  if(!REMOTE) S.engine = true;
  render0();
  var col = $('col'), miss = ROLE === 'phone' && L.mismatch && paired();
  if(down()) col.prepend(downNote());
  else if(miss && S.screen === MISS){ if(L.opt.module !== 'copy') by('#col > *').forEach(function(x){ if(!x.classList.contains('sample')) x.remove(); }); col.prepend(missNote()); }
  by('#col .item').forEach(function(it){
    var a = it.querySelector('.act'); if(!a) return;
    if(down() || miss && (S.screen === MISS || it.querySelector('.tile.mail'))) a.disabled = true;
  });
  if(down()) by('#newbtn').forEach(function(b){ b.disabled = true; });
  if(ROLE === 'phone' && L.sandbox) by('.sample').forEach(function(s){ s.textContent = paired() ? 'Sample data from your Mac’s Sandbox' : 'Sample data on this phone'; });
};
var drawModal0 = drawModal;
drawModal = function(a){
  drawModal0(a);
  if(!M) return;
  var miss = ROLE === 'phone' && L.mismatch && paired() && M.keys[M.i].indexOf(MISS) === 0;
  if(down() || miss){
    by('.btn', M.foot).forEach(function(b){ if(b.textContent !== 'Done') b.disabled = true; });
    M.foot.appendChild(h('div.info', {text:miss ? 'Update Talaria on this phone to change this.' : 'Changes are off until your Mac answers.'}));
  }
};

/* ---------- an answer that never came ---------- */
var act0 = act;
act = function(key, msg, doIt, undoIt){
  if(!REMOTE || L.lost === 'none') return act0(key, msg, doIt, undoIt);
  toast('The connection dropped. Checking with your Mac.');
  setTimeout(function(){
    if(L.lost === 'found') act0(key, msg, doIt, undoIt);
    else toast('Your Mac did not confirm this. Check before trying again.');
  }, 2200);
};

/* ---------- shared state, from the page around the two devices ---------- */
window.addEventListener('message', function(e){
  var m = e.data; if(!m || !m.link) return;
  var was = L, wasPaired = paired(), tick = m.tick;
  L = m.link;
  if(m.jump){ clear($('toasts')); closeModal(); if(REMOTE){ closeSettings(); S.screen = 'home'; } }
  if(tick){ by('[data-left]').forEach(function(x){ x.textContent = leftText(); }); if(L.code && L.code.left > 0) return; }
  if(m.theme) S.theme = m.theme;
  applyLook();
  if(REMOTE && !wasPaired && paired()){ connecting = false; S.screen = 'home'; if(!m.jump) toast('Connected to ' + MACNAME + '.'); }
  if(REMOTE && wasPaired && !paired()){ closeModal(); closeSettings(); S.screen = 'home'; }
  if(!REMOTE && !m.jump && L.devices.length > was.devices.length){
    var d = L.devices[L.devices.length - 1];
    if(addLayer) closeLayer(addLayer); if(S.settings === 'add') S.settings = 'devices';
    toast(d.name + ' is paired.', function(){ send('remove', {id:d.id}); });
  }
  if(S.settings === 'device' && !one()) S.settings = 'devices';
  if(M) drawModal(false); render(); drawSettings(); drawAdd();
});
S.engine = !REMOTE;
