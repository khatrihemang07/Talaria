'use strict';
/* Invented data only. A fixed seed, so every load gives the same eight months. */
var TODAY = '2026-12-24';
var MONTHS = ['2026-05','2026-06','2026-07','2026-08','2026-09','2026-10','2026-11','2026-12'];
var CAT_NAMES = ['Family','Home and bills','Groceries','Eating out','Travel and transport','Shopping','Friends and others','Loans','Investments','Other'];

function makeData(){
  var seed = 20261224;
  function r(){ seed = (seed * 16807) % 2147483647; return (seed - 1) / 2147483646; }
  function int(a, b){ return a + Math.floor(r() * (b - a + 1)); }
  function round(a, b, step){ return Math.round(int(a, b) / step) * step; }
  function pick(l){ return l[Math.floor(r() * l.length)]; }
  function digits(n){ var s = ''; for(var i = 0; i < n; i++) s += int(i ? 0 : 1, 9); return s; }
  function pad(n){ return (n < 10 ? '0' : '') + n; }

  var accounts = [
    {id:'nb', name:'Northway Bank', kind:'Savings', last:'2041'},
    {id:'hb', name:'Harbour Bank', kind:'Savings', last:'7788'},
    {id:'hc', name:'Harbour Card', kind:'Credit card', last:'5310'},
    {id:'nl', name:'Northway Loan', kind:'Loan', last:'9082'}
  ];
  var payees = {}, tx = [], n = 0;
  function payee(id, name, kind, cat, settled, raw){
    var slug = name.toLowerCase().replace(/[^a-z]+/g, '.').replace(/^\.|\.$/g, '');
    return (payees[id] = {id:id, name:name, kind:kind, cat:cat, settled:settled, raw:raw || name.toUpperCase(), upi:slug.split('.')[0] + '.' + id + '@nw'});
  }
  /* people the user has placed */
  payee('rent', 'Rent', 'person', 'Home and bills', true, 'MAHENDRA SETHWAL');
  payee('maid', 'Maid', 'person', 'Home and bills', true, 'LAXMI DEVGAN');
  payee('amma', 'Kamala Vedula', 'person', 'Family', true, 'KAMALA VEDU');
  /* people not yet placed */
  var big = [['rohan','Rohan Bhandiwad',5200,7800,'ROHAN BHAN'],['priya','Priya Nambissan',3400,5800,'PRIYA NAMB'],['karthik','Karthik Oruganti',2600,4800,'KARTHIK ORU']];
  var mid = [['neha','Neha Chitale'],['imran','Imran Qasmi'],['sandeep','Sandeep Harolikar'],['divya','Divya Pisharody'],['arjun','Arjun Mhatre']];
  big.forEach(function(p){ payee(p[0], p[1], 'person', 'Friends and others', false, p[4]); });
  mid.forEach(function(p){ payee(p[0], p[1], 'person', 'Friends and others', false); });
  var first = ['Ravi','Selvi','Manju','Babu','Farida','Gopi','Latha','Suresh','Anwar','Rekha','Murali','Shobha','Iqbal','Devi','Nagesh','Pushpa','Salim','Kiran'];
  var last = ['Autorickshaw','Vegetables','Flowers','Tender Coconut','Ironing','Tea Stall','K','M','R','S'];
  var tiny = [];
  for(var i = 0; i < 90; i++){
    var nm = first[i % first.length] + ' ' + last[(i * 3 + Math.floor(i / first.length)) % last.length];
    tiny.push(payee('s' + i, nm, 'person', 'Friends and others', false).id);
  }
  function shops(cat, list){ return list.map(function(s){ return payee(s[0], s[1], 'shop', cat, true).id; }); }
  var groceries = shops('Groceries', [['gbm','Greenbasket Mart'],['kirana','Kirana Corner'],['dairy','Morning Dairy'],['orchard','Orchard Lane Fruits']]);
  var eating = shops('Eating out', [['chai','Chai Adda'],['dosa','Dosa Point'],['spice','Spice Route Kitchen'],['tiffin','Tiffin Box'],['ember','Ember and Oat Cafe']]);
  var travel = shops('Travel and transport', [['cabs','Yellowkite Cabs'],['metro','Metro Top-up'],['fuel','Ridgeway Fuel'],['rail','Northline Rail Tickets']]);
  var shopping = shops('Shopping', [['cart','Cartwheel Online'],['loom','Loomhouse'],['gadget','Gadget Yard'],['paper','Papertrail Books']]);
  shops('Home and bills', [['volt','Voltgrid Electricity'],['fibre','Fibrelink Internet'],['talk','Talkwave Mobile'],['gas','Bluejet Gas Agency']]);
  shops('Other', [['pharm','Wellspring Pharmacy'],['salon','Comb and Co Salon'],['clinic','Lakeview Clinic']]);
  shops('Loans', [['emi','Northway Loan'],['cemi','Harbour Card EMI']]);
  shops('Investments', [['sip','Summit Index Fund'],['rd','Northway Recurring Deposit']]);
  var unsorted = [['u1','Sri Venkat Enterprise'],['u2','M S Traders'],['u3','KBR Agencies'],['u4','New Star Store'],['u5','Blue Lotus'],['u6','Anand Services'],['u7','RK Point']]
    .map(function(s){ return payee(s[0], s[1], 'shop', 'Not sorted', false).id; });
  payee('salary', 'Lumenfield Systems', 'shop', 'Other', true, 'LUMENFIELD SYSTEMS');
  payee('intn', 'Northway Bank interest', 'bank', 'Other', true, 'SAVINGS INTEREST');

  function printed(t){
    var p = payees[t.payee], a = accounts.filter(function(x){ return x.id === t.acct; })[0];
    var note = p.id === 'rent' ? 'rent' : p.id === 'maid' ? 'salary' : pick(['payment','upi','sent','NA']);
    if(t.acct === 'hc') return ['POS ' + a.last + 'XXXXXX ' + p.raw + ' BENGALURU IN'];
    if(p.id === 'emi') return ['ACH D- NORTHWAY LOAN XX9082 EMI ' + t.ref];
    if(p.id === 'sip' || p.id === 'rd') return ['ACH D- ' + p.raw + ' SIP ' + t.ref];
    if(p.id === 'salary') return ['NEFT CR-LUMN0000' + t.ref.slice(0, 3) + '-' + p.raw + '-SALARY'];
    if(p.id === 'intn') return ['CREDIT INTEREST CAPITALISED XX' + a.last];
    return ['UPI/' + (t.dir === 'in' ? 'CR' : 'DR') + '/' + t.ref + '/' + p.raw.slice(0, 12).trim() + '/NWBK/' + p.upi + '/' + note];
  }
  function push(date, amt, dir, pid, acct, extra){
    var t = {id:'t' + (++n), date:date, amt:amt, dir:dir, payee:pid, acct:acct, ref:digits(12), cat:null, note:''};
    for(var k in (extra || {})) t[k] = extra[k];
    if(dir === 'transfer'){
      var A = accounts.filter(function(x){ return x.id === t.acct; })[0], B = accounts.filter(function(x){ return x.id === t.to; })[0];
      t.printed = ['IMPS/DR/' + t.ref + '/OWN ' + B.name.toUpperCase() + ' XX' + B.last, (t.to === 'hc' ? 'PAYMENT RECEIVED - THANK YOU ' : 'IMPS/CR/') + t.ref + ' FROM XX' + A.last];
    } else t.printed = printed(t);
    tx.push(t); return t;
  }

  var cardBill = 41200;
  MONTHS.forEach(function(m, mi){
    var dim = new Date(2026, Number(m.slice(5)), 0).getDate(), dec = m === '2026-12';
    var cardTotal = 0;
    function d(day){ return m + '-' + pad(Math.max(1, Math.min(dim, day))); }
    function any(){ return d(int(1, dim)); }
    /* December: only the card statement is in, up to the 18th */
    function out(date, amt, pid, acct){
      if(dec && (acct !== 'hc' || date > '2026-12-18')) return;
      if(acct === 'hc') cardTotal += amt;
      push(date, amt, 'out', pid, acct);
    }
    var season = [1, .94, 1.04, 1.02, .97, 1.1, 1.06, 1][mi];
    out(d(3), mi < 4 ? 18000 : 19500, 'rent', 'nb');
    out(d(2), 4500, 'maid', 'nb');
    out(d(4), round(11000, 13500, 500), 'amma', 'nb');
    if(r() < .4) out(any(), round(1500, 4000, 100), 'amma', 'nb');
    big.forEach(function(p){ out(d(int(5, 14)), round(p[2], p[3], 100), p[0], 'nb'); if(r() < .45) out(d(int(16, 28)), round(900, 2600, 50), p[0], 'hb'); });
    mid.forEach(function(p){ if(r() < .85) out(any(), round(1200, 4800, 50), p[0], pick(['nb','nb','hb'])); });
    out(d(5), 42350, 'emi', 'nb');
    out(dec ? d(7) : d(12), 9800, 'cemi', 'hc');
    out(d(5), 25000, 'sip', 'nb');
    out(d(10), 12000, 'rd', 'nb');
    out(d(9), Math.round(int(2150, 2750)), 'volt', 'nb');
    out(d(7), 1179, 'fibre', 'hc');
    out(d(15), 599, 'talk', 'hb');
    if(mi % 2 === 0) out(d(int(18, 25)), 1105, 'gas', 'hb');
    var i;
    for(i = 0; i < 7; i++) out(d(int(1, dim)), int(320, 1900), pick(groceries), r() < .5 ? 'hc' : 'nb');
    for(i = 0; i < (mi === 6 ? 9 : 7); i++) out(d(int(1, dim)), int(240, mi === 6 ? 1600 : 1350), pick(eating), r() < .65 ? 'hc' : 'hb');
    for(i = 0; i < (mi === 6 ? 4 : 6); i++) out(d(int(1, dim)), int(230, mi === 6 ? 900 : 1900), pick(travel), r() < .5 ? 'hc' : 'nb');
    for(i = 0; i < 5; i++) out(d(int(1, dim)), Math.round(int(450, 3900) * season * (mi === 6 ? 1.35 : 1)), pick(shopping), r() < .85 ? 'hc' : 'nb');
    out(d(int(8, 24)), int(350, 1600), 'pharm', r() < .5 ? 'hc' : 'hb');
    if(r() < .6) out(any(), int(400, 900), 'salon', 'hb');
    if(mi === 2 || mi === 5) out(d(int(10, 20)), 1800, 'clinic', 'nb');
    for(i = 0; i < 4; i++) out(d(int(1, dim)), int(260, 1400), pick(unsorted), pick(['nb','hb','hb']));
    /* small ones, many of them bunched on the same days */
    var busy = []; for(i = 0; i < 8; i++) busy.push(int(1, dim));
    for(i = 0; i < 29; i++) out(d(i < 20 ? pick(busy) : int(1, dim)), round(10, 100, 5), pick(tiny), r() < .7 ? 'hb' : 'nb');
    for(i = 0; i < 4; i++) out(d(pick(busy)), round(20, 120, 5), pick(unsorted), 'hb');
    for(i = 0; i < 6; i++) out(d(int(1, dim)), round(20, 110, 5), pick(['chai','chai','dairy','kirana','metro']), r() < .25 ? 'hc' : 'hb');

    if(!dec){
      push(d(1), mi < 3 ? 236000 : 248000, 'in', 'salary', 'nb');
      push(d(dim), int(610, 940), 'in', 'intn', 'nb');
      push(d(int(6, 14)), round(1500, 5500, 100), 'in', pick(['rohan','priya','karthik']), 'nb');
      if(r() < .7) push(d(int(16, 27)), round(400, 2200, 50), 'in', pick(['neha','imran','divya']), 'hb');
      push(d(2), 30000, 'transfer', null, 'nb', {to:'hb'});
      push(d(16), cardBill, 'transfer', null, 'nb', {to:'hc', bill:true});
      cardBill = cardTotal;
    }
  });
  /* one refund */
  push('2026-11-19', 1499, 'in', 'loom', 'hc', {refund:true});

  var cover = {};
  MONTHS.forEach(function(m){
    var last = new Date(2026, Number(m.slice(5)), 0).getDate();
    cover[m] = m === '2026-12' ? {hc:18} : {nb:last, hb:last, hc:last, nl:last};
  });
  return {
    accounts:accounts, payees:payees, tx:tx, cover:cover, seq:n,
    cats:CAT_NAMES.map(function(c){ return {name:c, counts:c !== 'Loans' && c !== 'Investments'}; }),
    skipped:{},
    fromMail:true,
    senders:[
      {id:'a', from:'statements@northwaybank.example', what:'Northway Bank', on:true, back:'12'},
      {id:'b', from:'estatement@harbourbank.example', what:'Harbour Bank and Harbour Card', on:true, back:'12'},
      {id:'c', from:'loans@northwaybank.example', what:'Northway Loan', on:false, back:'6'},
      {id:'d', from:'statements@summitfunds.example', what:'Looks like an investment statement', on:false, back:'0'}
    ],
    passwords:{nb:true, hc:true, nl:false, hb:false},
    stops:[]
  };
}

/* the three things that stop, each with what it would add */
function makeStops(){
  function t(date, amt, pid, acct, raw){ return {date:date, amt:amt, dir:'out', payee:pid, acct:acct, printed:[raw]}; }
  return [
    {id:'pw', kind:'password', title:'A Harbour Bank statement needs a password', sub:'1 to 15 December, attached to a mail from estatement@harbourbank.example', acct:'hb', upto:15,
      add:[t('2026-12-02', 4500, 'maid', 'hb', 'UPI/DR/633600000201/LAXMI DEVGA/NWBK/laxmi.maid@nw/salary'), t('2026-12-04', 85, 'chai', 'hb', 'UPI/DR/633800000417/CHAI ADDA/NWBK/chai.chai@nw/upi'),
        t('2026-12-09', 599, 'talk', 'hb', 'UPI/DR/634300000985/TALKWAVE MOB/NWBK/talkwave.talk@nw/NA'), t('2026-12-11', 1240, 'kirana', 'hb', 'UPI/DR/634500001112/KIRANA CORNE/NWBK/kirana.kirana@nw/upi'),
        t('2026-12-13', 740, 'u4', 'hb', 'UPI/DR/634700001530/NEW STAR STO/NWBK/new.u4@nw/payment')]},
    {id:'acct', kind:'account', title:'A new account: ending 4417', sub:'Found in a statement from Northway Bank. Accept it to count it.', acct:'nc', upto:12, name:'Northway Card', type:'Credit card',
      add:[t('2026-12-03', 2350, 'loom', 'nc', 'POS 4417XXXXXX LOOMHOUSE BENGALURU IN'), t('2026-12-06', 890, 'spice', 'nc', 'POS 4417XXXXXX SPICE ROUTE KITCHEN BENGALURU IN'),
        t('2026-12-12', 3100, 'rail', 'nc', 'POS 4417XXXXXX NORTHLINE RAIL TICKETS IN')]},
    {id:'sum', kind:'figures', title:'A Northway Bank statement does not add up', sub:'1 to 10 December', acct:'nb', upto:10, printed:186420, gap:1200,
      add:[t('2026-12-02', 19500, 'rent', 'nb', 'UPI/DR/633600000333/MAHENDRA SET/NWBK/rent.rent@nw/rent'), t('2026-12-05', 42350, 'emi', 'nb', 'ACH D- NORTHWAY LOAN XX9082 EMI 633900000001'),
        t('2026-12-05', 25000, 'sip', 'nb', 'ACH D- SUMMIT INDEX FUND SIP 633900000002'), t('2026-12-09', 2410, 'volt', 'nb', 'UPI/DR/634300000777/VOLTGRID ELE/NWBK/voltgrid.volt@nw/NA')]}
  ];
}
