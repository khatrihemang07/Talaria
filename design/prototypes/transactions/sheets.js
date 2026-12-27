'use strict';
/* What opens over a place: the picker, menus, Who is this, the phone's detail, stops, settings. */

/* a small panel beside what was pressed; a sheet on a phone */
function popover(anchor, title, fill){
  var at = anchor.getBoundingClientRect();
  return openLayer('menu pop', title, function(l){
    add(clear(l.node), fill(l));
    l.scrim.classList.add('menuscrim');
    if(phone()) return;
    var d = $('device').getBoundingClientRect(), w = l.node.offsetWidth, hh = l.node.offsetHeight;
    var x = Math.min(at.left, d.right - w - 12), y = at.bottom + 6;
    if(y + hh > d.bottom - 12) y = Math.max(d.top + 12, Math.min(at.top - hh - 6, d.bottom - hh - 12));
    l.node.style.left = Math.max(d.left + 12, x) + 'px'; l.node.style.top = y + 'px';
  });
}
function openChoices(anchor, title, rows){
  var l = popover(anchor, title, function(l){
    return [h('h2', {text:title}), h('div.choices', null, rows.map(function(r, i){
      return h('button.nav', {'aria-pressed':String(!!r.on), 'data-f':'o-' + i, onclick:function(){ closeLayer(l); r.run(); }},
        r.cat ? catTile(r.cat, 'xs') : null, h('span.lbl', {text:r.label}), r.on ? icon('check') : null);
    }))];
  });
  var on = l.node.querySelector('[aria-pressed="true"]') || l.node.querySelector('button'); on.focus({preventScroll:true});
}
/* o: title, current, choose(cat), scope(cat) -> asks first */
function openPicker(anchor, o){
  var step = 'list', chosen = null, l;
  function chose(cat){
    if(o.tx && cat !== o.current && payments(o.tx.payee).filter(hasCategory).length > 1){ chosen = cat; step = 'scope'; l.draw(l); l.node.querySelector('[data-main]').focus(); return; }
    closeLayer(l);
    if(cat !== o.current) o.choose(cat, true);
  }
  l = popover(anchor, o.title, function(){
    if(step === 'scope'){
      var p = payeeOf(o.tx), n = payments(p.id).filter(hasCategory).length;
      return [h('h2', {text:'Move to ' + chosen}), h('div.scope', null,
        h('button.btn.primary', {'data-main':true, 'data-acts':true, 'data-f':'scope-all', onclick:function(){ closeLayer(l); o.choose(chosen, true); }}, 'All payments to ' + p.name),
        h('p.sub', {text:n + ' payments, and those still to come'}),
        h('button.btn', {'data-acts':true, 'data-f':'scope-one', onclick:function(){ closeLayer(l); o.choose(chosen, false); }}, 'Only this one'))];
    }
    if(step === 'new'){
      var field = h('input.field', {placeholder:'Name', 'aria-label':'New category name', maxlength:30, 'data-f':'newcat'});
      var err = h('p.err', {role:'alert'});
      var make = function(){
        var v = field.value.trim();
        if(!v || catInfo(v) || v === 'Not sorted'){ err.textContent = v ? 'That name is taken.' : 'Give it a name.'; field.setAttribute('aria-invalid', 'true'); field.focus(); return; }
        newCategory(v); chose(v);
      };
      return [h('h2', {text:'New category'}), field, err, h('div.actions', null, btn('Cancel', function(){ step = 'list'; l.draw(l); l.node.querySelector('button').focus(); }), btn('Add', make, '.primary', {'data-main':true}))];
    }
    return [h('h2', {text:o.title}), h('div.grid', null, allCats().concat(['Not sorted']).filter(function(c){ return c !== 'Not sorted' || o.current === c; }).map(function(c){
        return tint(h('button.pick', {'aria-pressed':String(o.current === c), 'data-f':'pick-' + slug(c), onclick:function(){ chose(c); }}, catTile(c), h('span', {text:c}), o.current === c ? icon('check') : null), c);
      })),
      h('button.nav.newcat', {'data-f':'pick-new', onclick:function(){ step = 'new'; l.draw(l); l.node.querySelector('input').focus(); }}, icon('plus'), h('span.lbl', {text:'New category'}))];
  });
  var first = l.node.querySelector('[aria-pressed="true"]') || l.node.querySelector('button'); first.focus({preventScroll:true});
}
function newCategory(name){ var u = addCategory(name), c = catInfo(name); c.color = 'grey'; c.icon = 'star'; return u; }
function pickFor(t, anchor){
  var key = anchor.getAttribute('data-f');
  openPicker(anchor, {title:'Category for ' + title(t), current:catOf(t), tx:t, choose:function(cat, all){
    var name = payeeOf(t).name;
    var undo = setCategory(t, cat, all);
    done(undo, all ? name + ' is now in ' + cat : 'This payment is now in ' + cat);
    if(!focusKey(key)) focusKey('row-' + S.sel);
  }});
}

/* ---------- who is this ---------- */
function openWho(){
  var total = whoList().length;
  var l = openLayer('modal who', 'Who is this?', function(l){
    var list = whoList(), x = list[0], body, foot;
    if(!x){
      body = h('div.whodone', null, h('span.bigicon', {'aria-hidden':'true'}, icon('check')), h('h2', {text:'Everyone is placed'}), h('p.sub', {text:'New names show up here as statements come in.'}));
      foot = btn('Done', function(){ closeLayer(l); }, '.primary', {'data-main':true});
    } else {
      var p = DB.payees[x.id];
      body = [h('div.whohead.big', null, face(x.id, 'xl'), h('h2', {text:p.name}), h('p.sub', {text:money(x.amt) + ' in ' + plural(x.n, 'payment') + ' · printed as ' + p.raw})),
        h('div.pays', null, outTo(x.id).slice(0, 4).map(function(t){ return h('div.pay', null, h('span', {text:dayShort(t.date)}), h('span.sub', {text:account(t.acct).name}), h('b', {text:money(t.amt)})); })),
        whoChips(p, 'sheet')];
      foot = [btn('Skip', function(){
          if(Date.now() - guard < 400) return; guard = Date.now();
          DB.skipped[p.id] = true; done(function(){ delete DB.skipped[p.id]; }, p.name + ' skipped');
        }), h('span.info', {text:'Placing them covers all their payments'})];
    }
    frame(l, {id:x ? x.id : 'done', name:'Who is this?', pos:x ? plural(list.length, 'name') + ' left' : '', body:body, foot:foot});
  });
  var first = l.node.querySelector('.whochips button, [data-main]'); if(first) first.focus({preventScroll:true});
}

/* ---------- the phone's detail ---------- */
function openDetailSheet(id){
  S.renaming = false;
  var l = openLayer('modal', 'Payment', function(l){
    var t = txById(l.tx || id);
    if(!t){ closeLayer(l); return; }
    l.tx = t.id;
    frame(l, {id:t.id, name:'Payment', body:detailParts(t, function(){ l.draw(l); }), foot:btn('Done', function(){ closeLayer(l); })});
  });
}
function openPayeeSheet(id){
  S.renaming = false;
  openLayer('modal', 'Every month', function(l){
    frame(l, {id:id, name:'Every month', body:payeeParts(id, function(){ l.draw(l); }), foot:btn('Done', function(){ closeLayer(l); })});
  });
}

/* ---------- what stops a statement ---------- */
function stopCards(){
  return DB.stops.length ? h('div.stops', null, DB.stops.map(function(s){
    var ic = s.kind === 'password' ? 'lock' : s.kind === 'account' ? 'card' : 'warn';
    var act = s.kind === 'password' ? 'Enter password' : s.kind === 'account' ? 'Look' : 'See figures';
    return h('div.surface.stopcard', null, h('span.stopic', {'aria-hidden':'true'}, icon(ic)),
      h('span.grow', null, h('b', {text:s.title}), h('small', {text:s.sub})),
      h('button.btn', {text:act, 'data-f':'stop-' + s.id, onclick:function(){ openStop(s); }}));
  })) : null;
}
function openStop(stop){
  openLayer('confirm stop', stop.title, function(l){
    function solve(counted, msg){
      closeLayer(l);
      var u = resolveStop(stop, counted); done(u, msg);
    }
    var kids = [h('h2', {text:stop.title}), h('p.sub', {text:stop.sub})];
    if(stop.kind === 'password'){
      var field = h('input.field', {type:'password', 'aria-label':'Password', 'data-f':'pw', autocomplete:'off'}), err = h('p.err', {role:'alert'});
      var open = function(){
        if(field.value.length < 4){ err.textContent = 'That password did not open it.'; field.setAttribute('aria-invalid', 'true'); field.focus(); return; }
        DB.passwords.hb = true; solve(true, plural(stop.add.length, 'payment') + ' added from Harbour Bank');
      };
      kids.push(h('label', null, h('span.label', {text:'Statement password (sample: any 4 characters)'}), field), err,
        h('div.actions', null, btn('Cancel', function(){ closeLayer(l); }), btn('Open statement', open, '.primary', {'data-main':true})));
    } else if(stop.kind === 'account'){
      kids.push(h('p', {text:stop.name + ', credit card ending 4417, with ' + plural(stop.add.length, 'payment') + ' of ' + money(sum(stop.add)) + '.'}),
        h('div.actions', null, btn('Not mine', function(){ solve(false, 'Account left out'); }), btn('Accept account', function(){ solve(true, stop.name + ' added'); }, '.primary', {'data-main':true})));
    } else {
      kids.push(h('dl.dl', null, h('dt', {text:'The statement says'}), h('dd', {text:money(stop.printed)}), h('dt', {text:'Its payments add up to'}), h('dd', {text:money(stop.printed - stop.gap)}), h('dt', {text:'Missing'}), h('dd', {text:money(stop.gap)})),
        h('p.sub', {text:'You can count the payments that were read, or leave the statement out.'}),
        h('div.actions', null, btn('Leave it out', function(){ solve(false, 'Statement left out'); }), btn('Count what was read', function(){ solve(true, plural(stop.add.length, 'payment') + ' added from Northway Bank'); }, '.primary', {'data-main':true})));
    }
    add(clear(l.node), kids);
  });
  var f = stack[stack.length - 1].node.querySelector('input, button'); if(f) f.focus();
}

/* ---------- the first statement, arriving ---------- */
var coming = [], comingAll = 0;
function prepareArriving(){
  coming = DB.tx.filter(function(t){ return monthOf(t) === '2026-11' && t.acct === 'nb' && t.dir !== 'transfer'; }).sort(newest).reverse();
  comingAll = coming.length;
  DB.tx = []; DB.accounts = DB.accounts.slice(0, 1); DB.cover = {'2026-11':{nb:0}};
}
function startArriving(){
  clearInterval(ticker);
  function step(){
    var more = coming.splice(0, Math.max(1, Math.round(comingAll / 8)));
    DB.tx = DB.tx.concat(more);
    DB.cover['2026-11'].nb = coming.length ? Number(more[more.length - 1].date.slice(8)) : 30;
    if(!coming.length){ clearInterval(ticker); ticker = null; }
    if(S.place !== 'money') return;
    var a = document.activeElement;
    if(!stack.length && !(a && typing(a))) render();
  }
  step();
  ticker = setInterval(step, 1500);
}
function arrivingCard(){
  var going = coming.length > 0;
  return h('div.surface.stopcard.arriving', {role:'status'}, h('span.stopic', {'aria-hidden':'true'}, going ? h('span.spin') : icon('check')),
    h('span.grow', null, h('b', {text:going ? 'Reading your first statement' : 'Northway Bank for November is in'}),
      h('small', {text:(going ? 'Northway Bank, November: ' + DB.tx.length + ' of ' + comingAll + ' payments so far' : DB.tx.length + ' payments read') + '. Other accounts come next.'}),
      h('span.prog', {'aria-hidden':'true'}, h('i', {style:'width:' + (DB.tx.length / comingAll * 100) + '%'}))),
    going ? null : btn('Show the sample year', function(){ S.state = 'normal'; reset(); }));
}

/* ---------- settings ---------- */
function openSettings(page){
  var cur = page || (phone() ? null : 'categories'), editing = null;
  var l = openLayer('settings', 'Categories and statements', function(l){
    var pages = [['categories','Categories','dots'],['statements','Statements','file']];
    var nav = h('nav.snav', {'aria-label':'Settings'}, phone() ? h('div.shead', null, h('h2', {text:'Settings'}), ibtn('Close', 'close', function(){ closeLayer(l); }, {'data-f':'set-close'})) : null,
      pages.map(function(p){ return h('button.nav', {'aria-current':cur === p[0] ? 'page' : null, 'data-f':'set-' + p[0], onclick:function(){ cur = p[0]; editing = null; l.draw(l); focusKey(phone() ? 'set-back' : 'set-' + p[0]); }}, icon(p[2]), h('span.lbl', {text:p[1]})); }));
    var pane = null;
    if(cur){
      var old = l.node.querySelector('.sbody'), top = old ? old.scrollTop : 0;
      pane = h('div.spane', null, h('div.shead', null,
          phone() ? ibtn('Back', 'back', function(){ var was = cur; cur = null; l.draw(l); focusKey('set-' + was); }, {'data-f':'set-back'}) : null,
          h('h2', {text:cur === 'categories' ? 'Categories' : 'Statements'}), ibtn('Close', 'close', function(){ closeLayer(l); }, {'data-f':'set-close'})),
        h('div.sbody', null, cur === 'categories' ? categoriesPage(l) : statementsPage(l)));
      setTimeout(function(){ var b = pane.querySelector('.sbody'); if(b) b.scrollTop = top; }, 0);
    }
    add(clear(l.node), phone() ? (cur ? pane : nav) : [nav, pane]);
  });
  function redraw(key){ render(); if(key) focusKey(key); }
  function categoriesPage(l){
    var rows = DB.cats.map(function(c){
      var key = slug(c.name);
      var name = h('input.field.bare', {value:c.name, 'aria-label':'Name of ' + c.name, 'data-f':'cn-' + key, maxlength:30});
      var rename = function(){
        var v = name.value.trim(), was = c.name;
        if(v === was) return;
        if(!v || v === 'Not sorted' || catInfo(v)){ name.value = was; toast(v ? 'That name is taken.' : 'A category needs a name.'); return; }
        renameCategory(was, v); done(function(){ renameCategory(v, was); }, 'Renamed to ' + v);
      };
      name.addEventListener('blur', function(){ if(name.isConnected) afterPress(rename); });
      name.addEventListener('keydown', function(e){ if(e.key === 'Enter'){ e.preventDefault(); e.stopPropagation(); name.blur(); } });
      var tile = tint(h('button.tilebtn', {'aria-label':'Icon and colour of ' + c.name, 'aria-expanded':String(editing === c), 'data-f':'ct-' + key, onclick:function(){ editing = editing === c ? null : c; l.draw(l); focusKey('ct-' + key); }}, catTile(c.name)), c.name);
      var row = h('div.catrow', null, tile, name,
        h('button.switch', {role:'switch', 'aria-checked':String(c.counts), 'aria-label':'Count ' + c.name + ' as spent', 'data-f':'sw-' + key, onclick:function(){ c.counts = !c.counts; done(function(){ c.counts = !c.counts; }, c.name + (c.counts ? ' counts as spent' : ' is shown on its own')); focusKey('sw-' + key); }}),
        ibtn('Remove ' + c.name, 'trash', function(){ removeCategory(c); }, {disabled:c.name === 'Other'}));
      if(editing !== c) return row;
      return h('div.editing', null, row,
        h('div.swatches', {role:'group', 'aria-label':'Colour'}, COLOURS.map(function(k){
          var b = h('button.sw', {'aria-label':k[1], title:k[1], 'aria-pressed':String(c.color === k[0]), 'data-f':'col2-' + k[0], onclick:function(){ var was = c.color; c.color = k[0]; done(function(){ c.color = was; }, 'Colour changed'); focusKey('col2-' + k[0]); }}, c.color === k[0] ? icon('check') : null);
          b.style.setProperty('--c', 'var(--cat-' + k[0] + ')'); return b;
        })),
        h('div.iconpick', {role:'group', 'aria-label':'Icon'}, ICONS.map(function(n){
          return h('button.ibtn', {'aria-label':n + ' icon', title:n, 'aria-pressed':String(c.icon === n), 'data-f':'ic-' + n, onclick:function(){ var was = c.icon; c.icon = n; done(function(){ c.icon = was; }, 'Icon changed'); focusKey('ic-' + n); }}, icon(n));
        })));
    });
    var field = h('input.field', {placeholder:'New category', 'aria-label':'New category name', 'data-f':'set-new', maxlength:30});
    function addIt(){
      var v = field.value.trim();
      if(!v || catInfo(v) || v === 'Not sorted'){ toast(v ? 'That name is taken.' : 'Give it a name.'); field.focus(); return; }
      field.value = ''; var u = newCategory(v); done(u, v + ' added'); focusKey('set-new');
    }
    field.addEventListener('keydown', function(e){ if(e.key === 'Enter'){ e.preventDefault(); e.stopPropagation(); addIt(); } });
    return [h('div.group', null, h('div.cathead', null, h('span', {text:'Category'}), h('span', {text:'Count as spent'})), rows), h('div.addrow', null, field, btn('Add', addIt))];
  }
  function removeCategory(c){
    var others = DB.cats.filter(function(x){ return x !== c; });
    openLayer('confirm', 'Remove ' + c.name, function(box){
      var sel = h('select.field', {'aria-label':'Move its payments to'}, others.map(function(x){ return h('option', {value:x.name, text:x.name}); }));
      sel.value = catInfo('Other') ? 'Other' : others[0].name;
      add(clear(box.node), [h('h2', {text:'Remove ' + c.name + '?'}), h('label', null, h('span.label', {text:'Move its payments to'}), sel),
        h('div.actions', null, btn('Cancel', function(){ closeLayer(box); }), btn('Remove', function(){
          var was = DB.cats.slice(), back = moveAll(c.name, sel.value);
          DB.cats = DB.cats.filter(function(x){ return x !== c; });
          if(S.fcat === c.name) S.fcat = '';
          editing = null; closeLayer(box); done(function(){ DB.cats = was; back(); }, c.name + ' removed');
        }, '.danger', {'data-main':true}))]);
    });
    stack[stack.length - 1].node.querySelector('select').focus();
  }
  function statementsPage(l){
    return [h('div.group', null, h('h3', {text:'Senders'}), DB.senders.map(function(s){
        return h('div.set', null, h('span.l', null, h('b', {text:s.what}), h('small', {text:s.from})),
          h('button.switch', {role:'switch', 'aria-checked':String(s.on), 'aria-label':'Read statements from ' + s.what, 'data-f':'snd-' + s.id, onclick:function(){ s.on = !s.on; done(function(){ s.on = !s.on; }, s.on ? 'Reading ' + s.what : 'Stopped reading ' + s.what); focusKey('snd-' + s.id); }}));
      })),
      h('div.group', null, h('h3', {text:'Accounts and passwords'}), DB.accounts.length ? DB.accounts.map(function(a){
        var has = DB.passwords[a.id];
        return h('div.set', null, h('span.l', null, h('b', {text:a.name}), h('small', {text:a.kind + ' ending ' + a.last + (has ? ' · password saved' : ' · no password saved')})),
          h('button.btn', {text:has ? 'Forget password' : 'Add password', 'data-f':'pwd-' + a.id, onclick:function(e){
            if(has){ DB.passwords[a.id] = false; done(function(){ DB.passwords[a.id] = true; }, 'Password forgotten'); focusKey('pwd-' + a.id); return; }
            popover(e.currentTarget, 'Password for ' + a.name, function(p){
              var f = h('input.field', {type:'password', 'aria-label':'Password', autocomplete:'off'});
              return [h('h2', {text:'Password for ' + a.name}), f, h('div.actions', null, btn('Cancel', function(){ closeLayer(p); }), btn('Save', function(){
                if(!f.value){ f.setAttribute('aria-invalid', 'true'); f.focus(); return; }
                DB.passwords[a.id] = true; closeLayer(p); done(function(){ DB.passwords[a.id] = false; }, 'Password saved'); focusKey('pwd-' + a.id);
              }, '.primary', {'data-main':true}))];
            });
            stack[stack.length - 1].node.querySelector('input').focus();
          }}));
      }) : h('p.sub', {text:'Accounts appear once a statement is read.'}))];
  }
  var first = l.node.querySelector('[aria-current="page"], .snav button'); if(first) first.focus({preventScroll:true});
}
function renameCategory(from, to){
  var c = catInfo(from);
  moveAll(from, to); c.name = to;
  if(S.fcat === from) S.fcat = to;
}
