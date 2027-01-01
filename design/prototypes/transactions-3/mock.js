/* Twelve still pictures, made from the app's real screens. Pressing a marked part shows the next. */
const $=(q,r=document)=>r.querySelector(q),$$=(q,r=document)=>[...r.querySelectorAll(q)];
const ic=n=>`<svg viewBox="0 0 24 24" aria-hidden="true">${ICONS[n]}</svg>`;
const inr=n=>(n<0?'−':'')+'₹'+Math.abs(Math.round(n)).toLocaleString('en-IN');
const el=h=>{const t=document.createElement('template');t.innerHTML=h.trim();return t.content.firstElementChild};
const CATS=[['Friends and others','violet','people',28400],['Home and bills','blue','house',29120],['Loans','red','bank',42350],['Investments','indigo','rising',37000],['Shopping','pink','bag',14860],['Family','orange','heart',13000],['Groceries','green','basket',7940],['Eating out','gold','utensils',6210],['Travel and transport','teal','train',3590]];
const tile=(i,c)=>`<span class="tx-tile" style="--c:var(--cat-${c})">${ic(i)}</span>`;
const seg=(list,on,go={})=>`<div class="seg" role="radiogroup">${list.map(x=>`<button type="button" role="radio" aria-checked="${x===on}"${go[x]?` data-go="${go[x]}"`:''}>${x}</button>`).join('')}</div>`;

/* ---------- the shell ---------- */
function shell(from,place){
  const app=el(REAL[from]);
  $('.tx-places',app).outerHTML=seg(['Analysis','Transactions','Accounts'],place,{Analysis:1,Transactions:5,Accounts:9}).replace('class="seg"','class="seg tx-places"');
  $('.nowbar',app)?.remove();
  return app;
}
/* ---------- charts, in the app's own manner ---------- */
function course(vals,{w=1068,h=300,max,dashFrom=1e9,labels=[],usual,ends=[],fill=true,unit=1e5,step=5e4,min=0,right=130,cls='in'}){
  const L=46,B=h-34,T=18,W=w-L-right,n=(usual||vals).length-1,X=i=>L+i/n*W,Y=v=>B-(v-min)/(max-min)*(B-T);
  const path=a=>a.map((v,i)=>(i?'L':'M')+X(i).toFixed(1)+' '+Y(v).toFixed(1)).join('');
  let s='';for(let v=min;v<=max;v+=step)s+=`<line class="${v===min?'zero':'grid'}" x1="${L}" x2="${w}" y1="${Y(v)}" y2="${Y(v)}"/><text class="axis" text-anchor="end" x="${L-8}" y="${Y(v)+4}">₹${v>=1e5?(v/1e5).toFixed(v%1e5?1:0)+'L':v/1e3+(v?'k':'')}</text>`;
  const solid=vals.slice(0,dashFrom+1),last=vals.length-1;
  if(fill)s+=`<path d="${path(vals)}L${X(last)} ${B}L${L} ${B}Z" fill="var(--accent)" opacity=".13"/>`;
  if(usual)s+=`<path d="${path(usual)}" fill="none" stroke="var(--text2)" stroke-width="2" stroke-dasharray="5 5" opacity=".75"/>`;
  s+=`<path d="${path(solid)}" fill="none" stroke="var(--money-in)" stroke-width="2.6" stroke-linejoin="round"/>`;
  if(dashFrom<last)s+=`<path d="${vals.slice(dashFrom).map((v,i)=>(i?'L':'M')+X(i+dashFrom)+' '+Y(v)).join('')}" fill="none" stroke="var(--money-in)" stroke-width="2.6" stroke-dasharray="4 5"/>`;
  s+=`<circle cx="${X(last)}" cy="${Y(vals[last])}" r="5" fill="var(--money-in)"/>`;
  labels.forEach(([i,t])=>s+=`<text text-anchor="middle" x="${X(i)}" y="${h-10}">${t}</text>`);
  ends.forEach(([i,v,t,dy=4,dx=10])=>s+=`<text x="${X(i)+dx}" y="${Y(v)+dy}" style="font-weight:650;fill:var(--text)">${t}</text>`);
  return `<div class="tx-plot"><svg viewBox="0 0 ${w} ${h}" width="100%" style="display:block">${s}</svg></div>`;
}
const spark=(v,stone)=>{const a=Math.min(...v),b=Math.max(...v),p=v.map((x,i)=>(i?'L':'M')+(3+i/(v.length-1)*100)+' '+(26-(x-a)/(b-a||1)*22)).join('');return`<svg class="spk" viewBox="0 0 110 30"><path d="${p}" fill="none" stroke="var(--${stone?'text2':'money-in'})" stroke-width="1.8"/></svg>`};
const wave=(seed,n,base,amp,slope=0)=>{let x=seed;return Array.from({length:n},(_,i)=>{x=(x*16807)%2147483647;return base+slope*i+amp*(x/2147483647-.5)+(i%4===0?amp*.9:0)})};

/* ---------- Analysis ---------- */
const PER=['This month','Last month','Last 3 months','Last 6 months','Last year','Custom'];
const period=(on,label,mid='')=>`<div class="tx-period">${seg(PER,on,{'This month':1,'Last 6 months':2,Custom:3})}${mid}<div class="step"><button class="ibtn boxed">${ic('back')}</button><b>${label}</b><button class="ibtn boxed">${ic('chevron')}</button></div><button class="btn">Today</button></div>`;
const SP=CATS.reduce((a,c)=>a+c[3],0);
const figs=(spent,note,inn,left)=>`<section class="figs4"><div class="l"><small>Spent</small><b>${inr(spent)}</b><p>${note}</p></div><div><small>Money in</small><b class="in">${inr(inn)}</b></div><div><small>Left over</small><b>${inr(left)}</b></div><div><small>Net balance</small><b>≈ ₹8,33,431</b><p>After cards ₹7,77,321</p></div></section>`;
const rowCat=([n,c,i,v],k)=>{const d=[-5440,-380,0,0,-7260,0,-1200,-2810,340][k],w=wave(k*77+5,7,10,3);return`<button class="tx-crow" style="--c:var(--cat-${c})">${tile(i,c)}<b class="cn">${n}</b><svg class="spark" viewBox="0 0 96 28" preserveAspectRatio="none"><path d="${w.map((y,j)=>(j?'L':'M')+(2+j*15)+' '+(24-y)).join('')}"/></svg><span class="ca">${inr(v)}</span><span class="cd">${Math.abs(d)<500?'as usual':inr(Math.abs(d))+(d>0?' more':' less')}</span></button>`};
function analysis(n){
  const app=shell('ana','Analysis'),a=$('.tx-analysis',app),cust=n===3,months=n===2||cust;
  const every=$('.tx-every',a),paid=$('.tx-paid',a);
  $('.tx-pane',every)?.remove();$('.tx-split',every).classList.add('full');$('header .sub',every).textContent='What goes out each month, and whether it has come';
  const over=el(REAL.over),large=$$('.tx-soon',over).find(x=>/Largest/.test(x.textContent)),strip=$('.tx-strip',over);
  // running spent against a usual month
  const day=[19500,32900,33800,76150,113150,118900,121100,122400,129900,131200,133000,134100,139800,141000,142600,145300,146900,149700,153800,156200,160900,163400,168200,173900,178100,SP];
  const usual=Array.from({length:31},(_,i)=>day[Math.min(i,25)]*1.0+[-17000,-12000,1900,-9000,1200,2500,4200,5200,6000,7100,8100,9300,9800,10900,11800,12200,13100,13600,14000,14300,14700,15200,15600,16000,16100,16750][Math.min(i,25)]+(i>25?(i-25)*5200:0));
  let chart,keys='';
  if(months){
    const mm=[...(cust?[['May',.97]]:[]),['Jun',.98],['Jul',.95],['Aug',.96],['Sep',1.02],['Oct',1.04],['Nov',1.12],['Dec',.96]];
    chart='<div class="cols7">'+mm.map(([m,f],j)=>{const cs=CATS.map((c,k)=>[c[1],c[3]*f*(k===4?.7+j*.12:1)]).reverse(),t=cs.reduce((a,c)=>a+c[1],0);return`<div class="k"><b>${inr(t/1000)}k</b>${cs.map(([c,v])=>`<i style="height:${v/900}px;background:var(--cat-${c})${j===mm.length-1?';opacity:.6':''}"></i>`).join('')}<span>${m}${j===mm.length-1?'<br>so far':''}</span></div>`}).join('')+'</div>';
    keys='<div class="keys">'+CATS.map(c=>`<span><i style="background:var(--cat-${c[1]})"></i>${c[0]}</span>`).join('')+'</div>';
  }else chart=course(day,{max:250000,usual,labels:[[0,'1 Dec'],[6,'7'],[13,'14'],[20,'21'],[25,'26'],[30,'31 Dec']],ends:[[30,usual[30],'Usual month'],[25,day[25],inr(SP),26,-30]]});
  const label=cust?'1 May 2026 to 31 December 2027':months?'June to 26 December 2026':'December 2026, so far';
  const ends=cust?`<div class="ends"><span class="mut">From</span><span class="field at" data-go="1">May 2026 ${ic('down')}</span><span class="mut">To</span><span class="field">2027 ${ic('down')}</span></div>`:'';
  a.innerHTML=period(cust?'Custom':months?'Last 6 months':'This month',label,ends);
  const sheet=el(`<div class="surface tx-sheet">${months?figs(SP*(cust?8:7),cust?'No statements after 26 December 2026 yet':'₹41,300 more than the time before',250475*(cust?8:7),(250475-SP)*(cust?8:7)):figs(SP,'₹16,750 less than usual by the 26th, mostly Shopping',250475,250475-SP)}<section class="tx-trend"><header>${seg(['Spending','In and out','Balance'],'Spending')}</header>${months?'':`<p class="tx-keyline"><span><i class="line"></i>Spent so far</span><span><i class="line dash"></i>A usual month</span></p>`}${chart}${keys}</section></div>`);
  const pair=el(`<div class="tx-pair"><section class="tx-cats-over"><header><h2>Categories</h2><span class="sub">${months?'Change from before':'Against a usual month'}</span></header><div class="rows">${CATS.map((c,k)=>rowCat(months?[c[0],c[1],c[2],c[3]*(cust?8:7)]:c,k)).join('')}</div><div class="total"><span>Spent</span><b>${inr(SP*(months?cust?8:7:1))}</b></div></section></div>`);
  if(!months)$$('.tx-prow',paid).forEach(r=>{const a=$('.tx-amt',r),c=$('small',r),k=parseInt(c.textContent);a.textContent=inr(+a.textContent.replace(/\D/g,'')/6);c.textContent=Math.max(1,Math.round(k/6))+(k>=9?' payments':' payment')});pair.append(paid);sheet.append(pair);a.append(sheet);
  const low=el('<div class="grid2"></div>');large.classList.add('box');$('h2',large).textContent='Largest payments';low.append(large);
  $$('.tx-line small',large).forEach(x=>x.textContent=x.textContent.replace('Nov','Dec'));low.style.gridTemplateColumns='1fr';
  a.append(low,every);strip.style.marginTop='16px';a.append(strip);
  if(cust){const days=Array.from({length:31},(_,i)=>`<button class="o">${i+1}</button>`).join('');
    const p=el(`<div class="pop" style="width:580px"><div class="ymd"><div><h4>Year</h4><div class="g1">${[2027,2026,2025,2024].map(y=>`<button class="o ${y===2026?'on':''}">${y}</button>`).join('')}</div></div><div><h4>Month</h4><div class="g3"><button class="o all" style="background:none">Whole year</button>${'Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec'.split(' ').map(m=>`<button class="o ${m==='May'?'on':''}">${m}</button>`).join('')}</div></div><div><h4>Day</h4><div class="g7"><button class="o all">Whole month</button>${days}</div></div></div><div class="under2">From <b>1 May 2026</b> to <b>31 December 2027</b><br><span class="mut">Or type it: “may 2026”, “12/6/26”, “2027”. 31 June becomes 30 June.</span></div></div>`);
    app._after=()=>{const f=$('.ends .field.at'),r=f.getBoundingClientRect();p.style.left=Math.min(r.left-10,innerWidth-600)+'px';p.style.top=r.bottom+8+'px';$('#root').append(p)};}
  if(n===4)app._after=()=>{const s=$('#scroll');s.scrollTop=$('.tx-paid').getBoundingClientRect().bottom-s.getBoundingClientRect().top-90};
  return app;
}

/* ---------- Transactions ---------- */
const DEC=['Saturday 26','Friday 25','Thursday 24','Tuesday 22','Monday 21','Saturday 19','Friday 18'];
function listOf(app,{mode='full',only,days=99}={}){
  const split=$('.tx-split',app),pane=$('.tx-listpane',app),sc=$('.lscroll',app);
  split.classList.add(mode);if(mode==='full')$('.tx-pane',app).remove();
  const chips=$('.tx-filters',app);chips.firstElementChild.remove();
  chips.prepend(el(`<span class="wrap"><button class="tx-chip">${ic('calendar')}<span>Dates</span>${ic('down')}</button></span>`));
  if(only)chips.children[2].remove();
  $('.countline',app).remove();
  const bal={'Harbour Bank':236124,'Northway Bank':597307,Cards:-38960};
  let est=3;
  $$('h3.tx-day',sc).forEach((h,i)=>{
    const list=h.nextElementSibling,rows=$$('.tx-row',list);
    const open={...bal};let used=0;
    for(const r of rows){
      const s=$('.who small',r),txt=s.textContent.replace($('.catname',r)?.textContent||'',''),acc=['Harbour Bank','Northway Bank','Harbour Travel Card','Harbour Card'].find(x=>txt.includes(x))||'Harbour Bank';
      if(only&&!only.includes(acc)){r.remove();continue}used++;
      const key=/Card/.test(acc)?'Cards':acc,amt=+$('.tx-amt',r).textContent.replace(/[^\d.]/g,'')*($('.tx-amt',r).textContent.includes('+')?1:-1);
      const said=(i<est?'≈ ':'')+inr(bal[key])+(key==='Cards'&&!only?' on 2 cards':'');
      const extra=txt.replace(acc,'').replace(/ · $|^ · /g,'').trim();
      if(mode==='full'){s.innerHTML=extra;if(!extra)s.remove()}
      $('.cell',r).after(el(`<span class="acol">${only&&only.length===1?`<span>${said}</span><small>balance after</small>`:`<span>${acc}</span><small>${said}</small>`}</span>`));
      $('.tx-amt',r).append(el(`<small>${said}</small>`));
      r.classList.remove('on');bal[key]-=amt;
    }
    if(only)$('.tx-foldbox',list)?.remove();
    const net=open['Harbour Bank']+open['Northway Bank'];
    if(i<DEC.length)$('.tx-dleft>span',h).textContent=DEC[i]+' December';
    h.dataset.m=i<DEC.length?'December 2026':'November 2026';
    const b=$('.tx-dbal',h);b.className='quietnet';b.textContent=only?'':(i<est?'≈ ':'')+'Net balance '+inr(net);
    if(only)$('.tx-dleft small',h)?.remove();
    if(!used||i>=days){list.remove();h.remove()}
  });
  const bar=el(`<div class="mbar"><button class="mo" ${only?'':'data-go="8"'}><span>December 2026</span>${ic('down')}</button><button class="ibtn sm" title="Newer month">${ic('up')}</button><button class="ibtn sm" title="Older month">${ic('down')}</button><span class="sums"></span></div>`);
  sc.before(bar);
  const sums={'December 2026':only?['₹61,480','₹85,000','31']:['₹1,82,470','₹2,50,475','84'],'November 2026':only?['₹72,905','₹85,000','44']:['₹2,11,866','₹2,50,475','97']};
  const show=()=>{const hs=$$('h3.tx-day',sc),t=sc.getBoundingClientRect().top+8,c=hs.filter(h=>h.getBoundingClientRect().top<=t).at(-1)||hs[0];if(!c)return;const m=c.dataset.m,x=sums[m];$('.mo span',bar).textContent=m;$('.sums',bar).innerHTML=`<span><b>${x[0]}</b> ${only?'out':'spent'}</span><span class="in"><b>${x[1]}</b> in</span><span>${x[2]} payments</span>`};
  sc.addEventListener('scroll',()=>{let hit=null;const t=sc.getBoundingClientRect().top+8;$$('h3.tx-day',sc).forEach(h=>{const n=h.nextElementSibling;if(n&&n.getBoundingClientRect().bottom>t&&!hit)hit=h});if(hit){const m=hit.dataset.m,x=sums[m];$('.mo span',bar).textContent=m;$('.sums',bar).innerHTML=`<span><b>${x[0]}</b> ${only?'out':'spent'}</span><span class="in"><b>${x[1]}</b> in</span><span>${x[2]} payments</span>`}});
  app._show=show;
  return split;
}
const DET=(x='')=>`<div class="ph"><span class="tx-face" style="--c:var(--cat-teal)">${ic('train')}</span><div class="g"><h3>Metro Top-up <button class="ibtn">${ic('pencil')}</button></h3><button class="tx-pill" style="--c:var(--cat-teal)">${ic('train')}<span>Travel and transport</span>${ic('down')}</button></div><span class="big">₹704</span>${x}</div><dl class="kv"><div><dt>Date</dt><dd>Friday 25 December, 9:14</dd></div><div><dt>Account</dt><dd>Harbour Card ·· 5310</dd></div><div><dt>Owed after</dt><dd>≈ −₹38,960 on 2 cards</dd></div><div><dt>Told by</dt><dd>PhonePe, no statement yet</dd></div></dl><textarea class="field" rows="1" placeholder="Add a note" style="width:100%;min-height:40px"></textarea>`;
function transactions(n){
  const app=shell('list','Transactions');
  if(n===7){
    const pane=$('.tx-pane',app),past=$$('.tx-sec',pane);listOf(app,{mode:'slid'});
    pane.innerHTML=`<div style="padding:16px 18px">${DET(`<button class="ibtn" data-go="5">${ic('close')}</button>`)}</div>`;const box=pane.firstElementChild;
    box.append(el(`<button class="act" style="margin-top:12px"><span>What was printed</span>${ic('down')}</button>`),...past);
  }else listOf(app);
  const row=$$('.tx-row',app).find(r=>/Metro Top-up/.test(r.textContent));
  const first=$$('.tx-row',app)[0];
  if(n===5||n===8){row.dataset.go=6;}
  if(n===6||n===7)row.classList.add('on');
  app._after=()=>{app._show();
    if(n===6){const r=row.getBoundingClientRect(),p=el(`<div class="peek">${DET()}<button class="act" style="margin-top:12px"><span>All 14 payments to Metro Top-up<br><span class="mut">₹12,644 in all, about ₹1,050 a month</span></span>${ic('chevron')}</button><button class="act"><span>What was printed</span>${ic('down')}</button></div>`);p.style.left=r.left+20+'px';p.style.top=r.bottom+8+'px';$('#root').append(p);$('.lscroll').dataset.go=5;}
    if(n===8){const r=$('.mo').getBoundingClientRect(),m=[['December 2026',182470],['November 2026',211866],['October 2026',196320],['September 2026',193010],['August 2026',181240],['July 2026',180455],['June 2026',185790],['May 2026',184300]];const p=el(`<div class="pop" style="width:430px;left:${r.left}px;top:${r.bottom+6}px">${m.map((x,i)=>`<button class="mi ${i?'':'on'}" data-go="5"><span>${x[0]}</span><i style="width:${x[1]/2119}%"></i><span>${inr(x[1])}</span></button>`).join('')}<div class="under2 mut">Spent in each month. Older months follow by scrolling.</div></div>`);$('#root').append(p)}};
  return app;
}

/* ---------- Accounts ---------- */
const brow=(i,t,s,a,note,sp,o={})=>`<button class="tx-brow sp ${o.kid?'kid':''}" ${o.go?`data-go="${o.go}"`:''}><span class="tx-btile ${o.stone?'stone':''}">${ic(i)}</span><span class="who"><b>${t}</b><small>${s}</small></span>${sp?spark(sp,o.stone):'<span></span>'}<span class="amt">${a}<small>${note}</small></span><span class="chev">${ic(o.open?'down':'chevron')}</span></button>`;
function accounts(){
  const app=shell('bal','Accounts'),b=$('.tx-bal',app);b.style.maxWidth='none';b.style.gridTemplateColumns='minmax(300px,4fr) minmax(0,7fr)';b.style.gap='32px';
  const net=$('.tx-net',b);$('input[type=date]',net)?.setAttribute('value','2026-12-26');
  $('.tx-netbox',net).innerHTML=`<h2>Net balance today</h2><p class="tx-netfig" style="font-size:46px">≈ ₹8,33,431</p><p class="aft"><span class="mut" style="font-size:15px">After cards</span><b>₹7,77,321</b></p><p class="sub" style="margin-top:6px">Worked out from payments since 19 December. The next statements set it right.</p>`;
  net.append(el(`<div style="margin-top:18px">${course([5.35,5.6,5.52,5.9,6.05,5.98,6.4,6.72,6.6,7.1,7.35,7.3,7.75,8.05,8.0,8.33].map(x=>x*1e5),{w:420,h:210,max:1e6,min:0,step:2.5e5,right:14,dashFrom:14,labels:[[1,'Jun'],[4,'Aug'],[8,'Oct'],[13,'Dec']]})}</div>`));
  $('.tx-groups',b).innerHTML=`
  <section class="tx-bgroup"><header><h2>Bank accounts</h2><span>≈ ₹8,33,431</span></header><div class="surface tx-brows">${brow('bank','Harbour Bank','·· 7788','₹2,36,124','≈ worked out',wave(3,14,10,6,.7),{go:10})}${brow('bank','Northway Bank','·· 2041','₹5,97,307','as of 24 Dec',wave(9,14,10,7,.9),{go:10})}</div></section>
  <section class="tx-bgroup"><header><h2>Cards</h2><span>−₹56,110</span></header><div class="surface tx-brows">${brow('card','Harbour Credit Cards','5 cards, 2 bills','−₹51,360','≈ worked out',wave(21,14,10,8,.1),{stone:1,go:11,open:1})}
  <div class="bhead"><span>One bill</span><span>−₹38,960</span></div>${brow('card','Harbour Card','·· 5310','','',null,{kid:1,stone:1})}${brow('card','Harbour Travel Card','·· 6628','','',null,{kid:1,stone:1})}
  <div class="bhead"><span>Own bill</span><span>−₹12,400</span></div>${brow('card','Harbour Fuel Card','·· 7005','','',null,{kid:1,stone:1})}
  <div class="bhead" style="padding-bottom:9px"><span>2 older cards, not used since March</span><span>${''}</span></div>
  ${brow('card','Uno Credit Cards','2 cards, 2 bills','−₹4,750','as of 18 Dec',wave(40,14,10,6),{stone:1,go:11})}</div></section>
  <section class="tx-bgroup"><header><h2>Loans</h2><span>−₹13,34,150</span></header><div class="surface tx-brows">${brow('house','Northway Loans','3 loans','−₹13,34,150','as of 30 Nov',[20,19,18,17,16,15,14],{stone:1,go:11})}</div></section>`;
  return app;
}
const bars=(inn,out,w=500)=>{const M='JFMAMJJASOND',h=170,mx=Math.max(...inn,...out),g=w/12;return`<svg viewBox="0 0 ${w} ${h}" style="display:block;width:100%;height:auto"><line class="grid" x1="0" x2="${w}" y1="140" y2="140" stroke="var(--line)"/>${inn.map((v,i)=>`<rect x="${i*g+6}" y="${140-v/mx*125}" width="${g/2-7}" height="${v/mx*125}" rx="3" fill="var(--money-in)" opacity="${i===11?.55:.9}"/><rect x="${i*g+g/2+1}" y="${140-out[i]/mx*125}" width="${g/2-7}" height="${out[i]/mx*125}" rx="3" fill="var(--text2)" opacity="${i===11?.4:.65}"/><text x="${i*g+g/2}" y="160" text-anchor="middle">${M[i]}</text>`).join('')}</svg>`};
const face=(t,h)=>`<span class="tx-face person s" style="--h:${h}">${t}</span>`;
function account(n){
  const group=n!==10,app=shell('list','Accounts'),tx=$('.tx',app),split=listOf(app,{only:group?['Harbour Card','Harbour Travel Card']:['Harbour Bank']});
  tx.classList.remove('filled');$('#scroll',app).style.overflowY='auto';split.classList.add('inpage');$('.tx-stops',app)?.remove();
  const name=group?'Harbour Credit Cards':'Harbour Bank';
  const title=n===12?`<input class="field" value="Everyday cards" style="width:280px;font-size:20px;font-weight:650"> <button class="btn primary" data-go="11">Save</button>`:`${name} <button class="ibtn" ${group?'data-go="12"':''}>${ic('pencil')}</button>`;
  const head=el(`<div><button class="crumb" data-go="9">${ic('back')}Accounts</button><div class="ahead"><span class="tx-btile ${group?'stone':''}" style="width:46px;height:46px">${ic(group?'card':'bank')}</span><div><h2>${title}</h2><p class="sub">${n===12?'The new name shows everywhere, past payments included.':group?'5 cards, 2 bills. Statements from April 2023 to 17 December 2026':'Savings account ·· 7788. Statements from January 2023 to 19 December 2026, nothing missing'}</p></div><div class="r"><b>${group?'−₹51,360':'≈ ₹2,36,124'}</b><span class="mut">${group?'≈ owed today, on 2 bills':'worked out since 19 December'}</span></div></div>
  <div style="display:flex;align-items:center;gap:16px;margin-bottom:10px">${seg(['3 months','6 months','Last year','All','Custom'],'Last year')}<span class="mut">27 December 2025 to 26 December 2026</span></div>
  <section class="surface box"><h3><span>${group?'What was owed':'Balance'}</span><span class="mut">${group?'Highest ₹84,200 on 14 October':'₹96,609 more than a year ago'}</span></h3>${course((group?wave(5,40,42000,24000,120):wave(8,40,130000,42000,2500)).map(Math.round),{h:230,max:group?100000:300000,step:group?25000:100000,right:16,dashFrom:38,labels:[[1,'Jan'],[8,'Mar'],[15,'May'],[21,'Jul'],[28,'Sep'],[35,'Nov']]})}</section>
  <div class="grid2"><section class="surface box"><h3><span>In and out by month</span><span class="mut">${group?'About ₹34,900 spent a month':'About ₹85,000 in, ₹76,900 out a month'}</span></h3>${bars(group?[30,33,31,36,35,30,33,36,34,40,42,12]:[85,85,85,88,85,85,85,86,85,85,85,85],group?[34,31,36,35,32,34,36,33,41,44,39,26]:[72,75,70,81,78,74,77,79,76,83,73,61])}<div class="keys"><span><i style="background:var(--money-in)"></i>${group?'Paid to the bills':'In'}</span><span><i style="background:var(--text2)"></i>${group?'Spent':'Out'}</span>${group?'':'<span>Moved to your own accounts: ₹12,000 a month, not counted</span>'}</div></section>
  <section class="surface box"><h3><span>Where it goes</span><span class="mut">Last year</span></h3>${(group?[['bag','pink','Shopping','₹1,62,300','38%'],['utensils','gold','Eating out','₹84,120','20%'],['train','teal','Travel and transport','₹61,480','15%'],['basket','green','Groceries','₹43,900','10%']]:[['house','blue','Home and bills','₹3,12,400','41%'],['people','violet','Friends and others','₹2,04,300','27%'],['heart','orange','Family','₹1,50,500','20%'],['basket','green','Groceries','₹52,700','7%']]).map(r=>`<button class="ln2">${tile(r[0],r[1])}<span class="g"><b>${r[2]}</b></span><span class="mut">${r[4]}</span><span class="a">${r[3]}</span></button>`).join('')}<p class="mut" style="margin:10px 0 2px">Most to</p>${(group?[['GY',330,'Gadget Yard','23 payments','₹92,140'],['CA',40,'Chai Adda','61 payments','₹38,210']]:[['R',258,'Rent','12 payments','₹2,34,000'],['KV',12,'Kamala Vedula','12 payments','₹1,50,500']]).map(r=>`<button class="ln2">${face(r[0],r[1])}<span class="g"><b>${r[2]}</b><small>${r[3]}</small></span><span class="a">${r[4]}</span></button>`).join('')}</section>
  <section class="surface box"><h3><span>What repeats</span><span class="mut">December so far</span></h3>${(group?[['Streambox','Around the 8th','₹649',1],['Cloud storage','Around the 12th','₹130',1],['Gym','Around the 28th','₹1,500',0]]:[['Salary','In, on the 1st','+₹85,000',1],['Rent','Around the 3rd','₹19,500',1],['Kamala Vedula','Around the 4th','₹13,000',1],['Electricity','Around the 28th','about ₹2,100',0]]).map(r=>`<button class="ln2"><span class="g"><b>${r[0]}</b><small>${r[1]}</small></span><span class="a">${r[2]}</span><span class="tickk ${r[3]?'':'no'}">${r[3]?ic('check'):''}</span></button>`).join('')}</section>
  <section class="surface box"><h3><span>${group?'Bills':'Lowest in each month'}</span><span class="mut">${group?'All paid on time but one':'Usually around the 28th'}</span></h3>${(group?[['17 December','Harbour Card, Travel Card','₹38,960','Due 5 January'],['10 December','Harbour Fuel Card','₹12,400','Due 30 December'],['17 November','Harbour Card, Travel Card','₹44,210','Paid 3 December'],['17 October','Harbour Card, Travel Card','₹41,020','Paid 7 November, 2 days late']]:[['December so far','on the 24th','₹1,98,300',''],['November','on the 28th','₹1,71,640',''],['October','on the 30th','₹1,62,910',''],['September','on the 27th','₹1,70,220','']]).map(r=>`<div class="ln2"><span class="g"><b>${r[0]}</b><small>${r[1]}</small></span><span class="a">${r[2]}${r[3]?`<small>${r[3]}</small>`:''}</span></div>`).join('')}</section></div>
  <h3 style="margin:22px 4px 0;font-size:17px">All transactions of this ${group?'group':'account'}</h3></div>`);
  tx.prepend(head);app._after=()=>{app._show();if(n===12){const f=$('.ahead input');f.focus();f.select()}};
  return app;
}

/* ---------- the twelve ---------- */
const F=[null,
['Analysis opens on this month',()=>analysis(1),'The line is what you have spent so far, against a usual month up to the same day. Overview is gone. Scroll down for categories and the rest.'],
['Last 6 months',()=>analysis(2),'For longer periods the same chart becomes a column per month, by category. Loans and investments are ordinary categories.'],
['Custom dates',()=>analysis(3),'As in your fin_01 app: year alone is enough, month and day if you want. It applies at once, without a Show button.'],
['The lower half of Analysis',()=>analysis(4),'Largest payments, then every month. Scroll to the very end for “Who is this?”.'],
['Transactions, full width',()=>transactions(5),'Today’s rows with no side panel. Each row says its account and what that account then held. Scroll: the month bar changes to November. Press “Metro Top-up”.'],
['Details, choice 1: a card at the row',()=>transactions(6),'Nothing moves and the list keeps its width. Press elsewhere to close. My pick.'],
['Details, choice 2: a panel that slides in',()=>transactions(7),'Only after pressing a row. More room for past months and other payments, but the list gets narrower. Close it with ✕.'],
['Jumping to a month',()=>transactions(8),'From the month bar. The bars show how much each month was.'],
['Accounts',()=>accounts(),'Balances, under its new name. Cards are grouped by bank, and show which share a bill. Press Harbour Bank or Harbour Credit Cards.'],
['A page for one account',()=>account(10),'Balance over time, its patterns, and at the bottom its own transactions with the same search, filters and month bar.'],
['A page for a group of cards',()=>account(11),'The same page for all its cards, with their bills and when each was paid. Press the pencil to rename.'],
['Renaming',()=>account(12),'In place, for a group or a single account.']];
let at=0,marks=true;
function show(n){
  at=n;location.hash=n;const root=$('#root');root.innerHTML='';const app=F[n][1]();root.append(app);app._after?.();
  $('#cap').innerHTML=`<select>${F.map((f,i)=>f?`<option value="${i}" ${i===n?'selected':''}>${i}. ${f[0]}</option>`:'').join('')}</select><p>${F[n][2]}</p><button id="mk">${marks?'Hide':'Show'} marks</button><button id="th">Light or dark</button><button id="pv">← Before</button><button id="nx">Next →</button>`;
  $('#cap select').onchange=e=>show(+e.target.value);$('#pv').onclick=()=>show(n>1?n-1:12);$('#nx').onclick=()=>show(n<12?n+1:1);
  $('#mk').onclick=()=>{marks=!marks;document.body.classList.toggle('marks',marks);$('#mk').textContent=(marks?'Hide':'Show')+' marks'};
  $('#th').onclick=()=>{const h=document.documentElement;h.dataset.theme=h.dataset.theme==='dark'?'light':'dark'};
  document.body.classList.toggle('marks',marks);
}
$('#root').addEventListener('click',e=>{const g=e.target.closest('[data-go]');e.preventDefault();if(g)show(+g.dataset.go)});
addEventListener('keydown',e=>{if(e.target.matches('input,textarea,select'))return;if(e.key==='ArrowRight')$('#nx').click();if(e.key==='ArrowLeft')$('#pv').click();if(e.key==='Escape'&&(at===6||at===7||at===8))show(5)});
show(+location.hash.slice(1)||1);
