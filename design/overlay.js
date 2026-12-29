// What Locket shows over the game, on a copy of League's HUD: Riot's own layout data and art, and for what that lacks (teammates, buffs, stats, the quest slot, announcements) places measured on frames of real 2026 games.
// Everything with class "hx" is Locket, styled in League's own Hextech HUD language (Beaufort, Spiegel, dark teal-obsidian plates and antique-brass frames) and placed in the gaps League leaves.
window.OVER=({F,cdn,name,tall,item,crest,curve})=>{
const LG='https://raw.communitydragon.org/latest/game/assets/',H='ux/lol/clarity_hudatlas.png',pic=(f,z)=>`<img alt="" style="width:${z}px;height:${z}px" src="${cdn+F.patch}/img/${f}">`;
// A piece of League's art: source rectangle [x,y,x2,y2] drawn at [x,y,w,h]. Text takes League's point sizes.
const art=(f,[a,b,c,d],[x,y,w=c-a,h=d-b],cls='',st='')=>`<i class="${cls}" style="left:${x}px;top:${y}px;width:${w}px;height:${h}px;background:url(${LG+f}) ${-a*w/(c-a)}px ${-b*h/(d-b)}px/${({[H]:1024})[f]||0?1024*w/(c-a)+'px':'auto'};${st}"></i>`;
const box=(x,y,inner,cls='',st='')=>`<div class="${cls}" style="left:${x}px;top:${y}px;${st}">${inner}</div>`;
const txt=(x,y,w,t,pt,col,o={})=>`<b class="${o.cls||''}" style="left:${x}px;top:${y}px;width:${w}px;font-size:${(pt*4/3).toFixed(1)}px;color:${col};text-align:${o.a||'center'};${o.ol?'text-shadow:0 0 1px #000,1px 0 1px #000,-1px 0 1px #000,0 1px 1px #000,0 -1px 1px #000,1px 1px 1px #000':''};${o.st||''}">${t}</b>`;
const CREAM='#f0e6d2',SCORE='#fff88c',GREY='#cccccc',TEAL='#a0cecc',GOLD='#fff799',BLUE='#4fa1ea',RED='#e73f2c',many=n=>Math.abs(n).toLocaleString('en-US'),short=n=>{const a=Math.abs(n);return a>=1000?'+'+(a/1000).toFixed(1).replace(/\.0$/,'')+'k':'+'+a};

// ---- Locket's marks ----
// What there is to say. Every number is an example.
const SAY={level:6,cs:9,buy:{lane:[3118,650],tab:[3118,650],jungle:[3071,450],fight:[3157,0],shop:[3118,0,[2055]],baron:[3157,1150]},due:{lane:[['grubs','Grubs','up'],['dragon','Dragon','3m'],['cannon','Cannon wave','0:48']],jungle:[['herald','Herald','4m'],['dragon','Dragon','2m']],fight:[['baron','Baron','up'],['elder','Elder','0:41'],['cannon','Cannon wave','0:15']],baron:[['inhib','Their inhibitor is back','3:40','red'],['baron','Your Baron buff','2:10','us'],['dragon','Dragon','4m'],['cannon','Cannon wave','0:35']]}};
// The power curve in a Hextech plate at the top left, below League's target frame (screen y<=150 on 1080p) and well above chat (y>=780). Hold Tab in game (or drag here) to move any mark; double/right-click puts it back.
const CV0=[-516,218],CV_W=184,CV_H=75; // grid coords in .hud.top1 (which starts at screen x=480); resets to screen (16, 196)
const MOVE='<svg class="mv" width="11" height="11" viewBox="0 0 11 11" fill="none" stroke="#c8aa6e" stroke-width="1.2" stroke-linecap="round"><path d="M5.5 1v9M1 5.5h9M5.5 1L4 2.5M5.5 1L7 2.5M5.5 10L4 8.5M5.5 10L7 8.5M1 5.5L2.5 4M1 5.5L2.5 7M10 5.5L8.5 4M10 5.5L8.5 7"/></svg>';
const fight=(me=103,foe=238,lvl=SAY.level,drag=false)=>{const c=curve(me,foe),W=158,h=38,t=c.turns.find(t=>t>lvl),top=Math.max(...c.soft.map(Math.abs))||1,soft=c.soft.map(x=>x/top*1.3),most=1.3,v=soft[(lvl-1)*2],who=l=>{const p=c.parts.find(p=>l>=1+p[1]/2&&l<=1+p[2]/2);return p?p[0]?'Strong':'Careful':''},all=c.soft.reduce((s,x)=>s+x,0),flat=!c.turns.length,now=who(lvl),word=flat?Math.abs(all)<1?'Even':all>0?'Strong':'Careful':now||who(t)||who(t-1),svg=CURVE.light({...c,soft,turns:[]},W-68,h).replaceAll('#6fd08c','#26b3a3').replaceAll('#ff7b6b','#cf4332').replaceAll('#8b9197','#6b5e42');
  return!t&&!flat?'':box(...CV0,`<div class="cvg">${svg}</div>${MOVE}<i class="lv" style="left:${13+(lvl-1)/17*W}px;top:${8+h/2-(h/2-4)*Math.sign(v)*(Math.abs(v)/most)**.8}px"></i><span class="t12"><em class="${word=='Strong'?'up':word=='Even'?'':'dn'}">${word}</em> ${flat?'all lane':`${now||!who(t)?'until':'from'} level <b>${t}</b>`}</span>`,'hx cv'+(drag?' drag':''))};
// Next item or component to recall for, docked flush to the inventory's top brass rail (y=1030) and aligned to League's gold bar below (x=986).
// About to shop, with the gold there or while dead, what else to get stands beside it, each behind a line.
const part=i=>`<img alt="" src="${cdn+F.patch}/img/item/${i}.png">`,SIEGE=LG+'characters/sru_orderminionsiege/hud/bluemechcannon_square.png';
const buy=([i,need,also=[]]=SAY.buy.lane,free=false)=>box(986,1006,`${item(i)}${need<=0?'<b class="rdy">Ready</b>':`<b>${many(need)}</b>`}${also.map(i=>'<s></s>'+part(i)).join('')}`,'hx buy1'+(need<=0||free?' ready':''));
// Minions against your usual, subordinate under League's own CS number in your row (x=367..415, y=29..47). Only from 5 away.
const cs=()=>box(367,50,`${SAY.cs>0?'+':'−'}${many(SAY.cs)}`,'hx cs '+(SAY.cs>0?'up':'dn'));
// Anti-heal icon on enemy healer rows of the Tab scoreboard, under their CS number.
const ah=()=>box(980,50,part(3916),'hx ah');
// Always in this order: an inhibitor that's down, in its team's colour as on the minimap; the Baron's pit; the dragon's; the next cannon wave, but not for a jungler. A buff that runs stands in its pit's place, in the colour of who has it. The plate ends left of League's frame rate (x=1430) and grows to the left, so nothing moves when an inhibitor falls.
const timers=(when='lane')=>`<div class="hx due${when=='tab'?' free':''}">${(SAY.due[when]||SAY.due.lane).map(([k,n,t,whose=''])=>`<span class="${t=='up'?'now':whose}" title="${n}">${k=='inhib'?'<i class="inh"></i>':`<img alt="${n}" src="${k=='cannon'?SIEGE:RIOT.camp[k]}">`}<b>${t=='up'?'UP':t}</b></span>`).join('')}</div>`;
// Gold in items along each row's divider seam (y=row+80, clear of blue trinkets y<=63 and red spells y<=70) and header band (y=331): brass center diamond + metallic bar.
const lead=(n,y,most)=>{if(!n)return'';const w=Math.max(6,Math.round(Math.abs(n)/most*56)),l=n>0;return box(800,y,`<i class="ln ${l?'us':'them'}" style="${l?'right':'left'}:3px;width:${w}px"></i><i class="mid1"></i><b class="${l?'us':'them'}" style="${l?'right':'left'}:${w+8}px">${short(n)}</b>`,'hx ld')};
const key=(f,k)=>`<span class="ab1"><img alt="" src="${cdn+F.patch}/img/spell/${f}"><b>${k}</b></span>`;
const card=(r,say,tip)=>`<div class="hx say">${tip?`<p class="last">Hold ${key(F.guides[103].icons[2][1],'E')} until ${key('ZedW.png','W')} is used</p><i class="rule"></i>`:''}<b>${crest(r,22)}${r}</b><span>${say}</span></div>`;

// ---- League's loading screen ----
const US=[[266,'Gold III',[4,12],8010,'Aatrox main'],[64,'Silver I',[4,11],8010,'Lost last 3'],[103,'Gold II',[4,14],8112,'Ahri main'],[222,'Platinum IV',[4,7],8008,'Won last 4'],[412,'Gold IV',[4,14],8439,'Rarely plays this']];
const THEM=[[420,'Gold I',[4,6],8010,'Only plays Illaoi'],[254,'Platinum III',[4,11],8010,'Vi main'],[238,'Emerald IV',[4,14],8112,'Only plays Zed'],[51,'Gold II',[4,7],8021,'Won 48% of 25'],[267,'Unranked',[4,3],8214,'First game on Nami']];
const FR={Gold:[8,[480,25,894,773],[13,37,356,643]],Silver:[8,[21,25,435,772],[13,37,356,642]],Platinum:[12,[34,32,464,782],[7,36,369,643]],Emerald:[12,[494,25,923,783],[7,30,368,650]],Unranked:[6,[541,49,937,764],[22,54,342,617]]};
const load=([c,r,ss,k,fact],i,y,tip)=>{const[a,src,at]=FR[r.split(' ')[0]],f=`ux/loadingscreen/loadingscreen_frames_atlas${a}.png`,z=1024*at[2]/(src[2]-src[0]),sp=(j,x)=>`<img alt="" style="left:${x}px;top:561px" width="35" src="${cdn+F.patch}/img/spell/${F.spells[ss[j]][1]}">`;
 return`<div class="lcard" style="left:${-12+i*390}px;top:${y}px"><div class="sp1">${tall(c)}</div><i class="hx shade"></i><i class="low"></i>${art(f,src,at,'',`background-size:${z}px auto`)}
 ${txt(35,498,314,name(c),18,CREAM)}<img alt="" width="64" style="left:158px;top:547px;border-radius:50%" src="${cdn+F.patch}/img/profileicon/${[588,29,4568,3543,685][i]}.png">${sp(0,259)}${sp(1,302)}<img alt="" width="40" style="left:47px;top:559px" src="${cdn}img/${F.runes[k][1]}">${card(r,fact,tip)}</div>`};

// ---- League's scoreboard ----
// blue, red: champion, level, kills, creep score, items
const ROWS=[[266,7,'1/1/0',61,[1055,3133,1001],420,7,'1/1/0',66,[1055,3044,1036]],[64,6,'1/2/1',38,[3134,1001],254,6,'2/0/0',44,[3044,1001,1036,1036]],[103,6,'1/0/1',52,[1056,3802,1001,2003],238,6,'0/1/0',46,[1055,3134,2003]],[222,6,'0/1/1',55,[1055,1037,1001],51,6,'1/0/0',60,[1055,1037,1001,1036]],[412,5,'0/0/2',8,[3067,1001],267,5,'0/1/1',6,[1001,1028]]];
const worth=a=>a.reduce((t,i)=>t+(F.items[i]?.[1]||0),0);
const SB='ux/scoreboard/scoreboardatlas.png',board=()=>{const d=ROWS.map(r=>worth(r[4])-worth(r[9])),all=d.reduce((a,x)=>a+x,0),most=Math.max(1000,...[all,...d].map(Math.abs));
 const half=(x,[c,l,k,cs,its],ss)=>`${ss.map((s,i)=>`<img alt="" width="28" style="left:${x+44}px;top:${12+i*30}px" src="${cdn+F.patch}/img/spell/${F.spells[s][1]}">`).join('')}<img alt="" width="56" style="left:${x+112}px;top:13px;border-radius:50%;box-shadow:0 0 0 2px #4b3d22" src="${cdn+F.patch}/img/champion/${F.champs[c][1]}.png"><u style="left:${x+148}px;top:49px">${l}</u>${txt(x+200,29,48,cs,13,SCORE)}${txt(x+256,29,80,k,13,GREY)}${[0,1,2,3,4,5,6].map(i=>`<em style="left:${x+360+i*38}px;top:27px">${i==6?item(3340):its[i]?item(its[i]):''}</em>`).join('')}`;
 return`<div class="hud mid"><i style="left:156px;top:262px;width:1286px;height:517px;background:url(${LG+SB}) ${-6*1286/1124}px ${-23*517/452}px/${2048*1286/1124}px ${512*517/452}px"></i>${txt(726,290,50,3,19,BLUE,{a:'right'})}${art(H,[935,305,955,324],[788,293,23,22])}${txt(824,290,51,4,19,RED,{a:'left'})}
 ${ROWS.map((r,i)=>box(0,347+i*82,`${i==2?art(SB,[1146,26,1664,99],[167,0,631,82],'','background-size:'+2048*631/518+'px auto'):''}${half(167,r.slice(0,5),US[i][2])}${half(766,r.slice(5),THEM[i][2])}${i==2?cs():''}${i==0||i==4?ah():''}`,'row')).join('')}
 ${lead(all,331,most)}${d.map((n,i)=>lead(n,347+i*82+(i==4?74:80),most)).join('')}</div>`};

// ---- League's HUD while playing ----
const bx=[547,621,695,768],slot=i=>[990+54*(i%3),1052+52*(i>2)];
const face=(c,z,cls='')=>`<img alt="" class="${cls}" style="width:${z}px;height:${z}px;border-radius:50%" src="${cdn+F.patch}/img/champion/${F.champs[c][1]}.png">`;
// The camps of one monster with League's own timers on, on the map: left and top, from 0 to 1. The enemy's too, where your team saw them cleared.
const CAMPS=[[.26,.47,'2:38'],[.26,.56,'0:41'],[.47,.64,'1:05'],[.52,.73,'2:12'],[.57,.82,'1:20'],[.67,.7,'2m+'],[.33,.3,'2m+'],[.53,.36,'1:48'],[.48,.27,'3:02'],[.74,.53,'0:25']];
const league=(when,up)=>{const jg=when=='jungle',me=jg?254:103,ic=jg?[...'QWER'].map(k=>[k,'Vi'+k+'.png']):F.guides[103].icons,ax=[544,618,692,766];
 return`<div class="hud low1">${box(127,1044,[['62','72'],['34','34'],['0.77','5'],['0%','330']].map(r=>`<span>${r[0]}</span><span>${r[1]}</span>`).join(''),'stats')}${art(H,[198,654,770,826],[423,1030])}${box(489,1054,pic(jg?'passive/ViPassive.png':'passive/Ahri_SoulEater2.png',48))}${ic.map((a,i)=>box(ax[i],1053,pic('spell/'+a[1],66),i==3&&!up?'off':'')+txt(ax[i]-5,1100,14,'QWER'[i],12,'#fff',{ol:1})).join('')}${[4,jg?11:14].map((x,i)=>box(852+i*56,1054,pic('spell/'+F.spells[x][1],48))+txt(847+i*56,1086,14,'DF'[i],12,'#fff',{ol:1})).join('')}
 ${(jg?['ViW','SummonerSmite']:['AhriW','SummonerHaste']).map((f,i)=>box(450+45*i,up?918:985,pic('spell/'+f+'.png',38))).join('')}
 ${up?bx.map(x=>art(H,[482,197,540,253],[x,995])).join('')+txt(629,955,150,'LEVEL UP! +1',14,TEAL):''}
 ${art(H,[2,919,461,937],[491,1145])}${art(H,[2,942,461,960],[491,1166])}${txt(491,1144,461,'892 / 940',14,'#fff',{ol:1})}${txt(491,1165,461,'402 / 688',14,'#fff',{ol:1})}
 <div style="left:335px;top:1048px">${face(me,126)}</div>${art(H,[1,653,164,820],[321,1033])}${txt(421,1158,22,6,13,'#fff')}
 ${box(1222,1062,box(9,14,pic('spell/SummonerTeleport.png',42)),'quest')}${art('ux/lol/clarity_hudatlasupdate.png',[9,416,259,586],[973,1030,258,178],'','background-size:'+1024*258/250+'px auto')}${(jg?[3044,1001,1036,1036]:[1056,3802,1001,2003]).map((x,i)=>box(...slot(i),item(x))).join('')}${txt(1021,1080,14,1,13,'#fff',{ol:1})}${box(1155,1057,item(3340).replace('<img','<img style="width:38px;height:38px"'))}${art(H,[6,603,204,636],[986,1161,163,27])}${txt(1042,1161,66,when=='shop'?'2,630':when=='baron'?'1,450':'850',20,GOLD)}</div>
 <div class="hud top1">${art(H,[720,486,1019,531],[1125,-1,475,38],'','background-size:'+1024*475/299+'px '+1024*38/45+'px;background-position:'+-720*475/299+'px '+-486*38/45+'px')}${txt(1188,8,29,3,14,BLUE,{a:'right'})}${art(H,[912,309,935,324],[1220,11,19,13],'','background-size:845px auto;background-position:-753px -255px')}${txt(1242,8,29,4,14,RED,{a:'left'})}${art(H,[935,305,955,324],[1301,9,15,17],'','background-size:768px auto;background-position:-701px -229px')}${txt(1321,8,81,'1/0/1',13,GREY,{a:'left'})}${art(H,[978,302,999,327],[1426,9,16,20],'','background-size:780px auto;background-position:-745px -230px')}${txt(1447,8,35,52,13,SCORE,{a:'left'})}${art(H,[897,448,917,466],[1509,9])}${txt(1534,8,51,when=='fight'?'21:40':when=='baron'?'22:10':jg?'11:20':'8:12',12,GREY,{a:'left'})}${txt(1430,40,160,'FPS: 144 &nbsp; 22 ms',10,GREY,{a:'right'})}
 ${when=='fight'?`<div class="feed" style="left:1470px;top:180px">${face(103,34)}${art(H,[935,305,955,324],[50,12,16,16])}${face(238,34)}</div>`:''}</div>
 <div class="hud map1"><img alt="" style="left:1309px;top:907px;width:274px;height:274px;background:#05080a;filter:brightness(.8)" src="${LG}maps/info/map11/2dlevelminimap_base_baron1.png">${art(H,[35,90,345,401],[1290,889])}${jg?CAMPS.map(([x,y,t])=>txt(1309+274*x-25,907+274*y-8,50,t,11,'#fff',{ol:1})).join(''):txt(1480,1080,50,when=='fight'?'0:41':when=='baron'?'3m+':'2m+',11,'#fff',{ol:1})}${[266,jg?103:64,222,412].map((c,i)=>box(1313+71*i,815,face(c,54,'ally')+'<s></s>')).join('')}</div>
 ${when=='fight'?`<div class="call">${face(103,48)}<b>Enemy slain</b>${face(238,48)}</div>`:''}`};
// Which marks each moment has. The curve sits at the top left below the target frame (like every mark, it can be dragged anywhere with Tab); it leaves after its last turn, or at 14:00.
const marks=when=>`<div class="hud low1">${buy(SAY.buy[when]||SAY.buy.lane,when=='tab')}</div><div class="hud top1">${timers(when)}${when=='jungle'?fight(254,64):['fight','baron'].includes(when)?'':fight(103,238,SAY.level,when=='tab')}</div>`;
const over=(when,ground='')=>when=='load'?`<div class="ls1" style="background-image:url(${LG}ux/loadingscreen/srbackground.png)"><div class="ls2">${US.map((x,i)=>load(x,i,14)).join('')}<p class="tip0">Wards placed in the river help you see the enemy jungler coming.</p>${THEM.map((x,i)=>load(x,i,736,i==2)).join('')}</div></div>`
:`<div class="rift ${ground}"><i style="background-image:url(${LG}maps/info/map11/grasstint.png)"></i></div>${when=='tab'?board():''}${league(when,when=='up')}${marks(when)}`;
return over};
const INHIB='https://raw.communitydragon.org/latest/game/assets/ux/minimap/icons/inhibitor.png';
document.head.insertAdjacentHTML('beforeend',`<style>
@font-face{font-family:Beaufort;src:url(https://raw.communitydragon.org/latest/game/assets/ux/fonts/beaufortforlol-bold.otf)}@font-face{font-family:Spiegel;src:url(https://raw.communitydragon.org/latest/game/assets/ux/fonts/spiegel-regular.otf)}@font-face{font-family:Spiegel;font-weight:600;src:url(https://raw.communitydragon.org/latest/game/assets/ux/fonts/spiegel-semibold.otf)}
/* League places its HUD on a 1600x1200 grid. --u is that grid's size on a 1080p screen: height/1200 times League's HUD scale (1 by default). */
#win.game{--u:.9;font-family:Beaufort;font-weight:400}.hud{position:absolute;width:1600px;height:1200px;transform:scale(var(--u));pointer-events:none}.hud *,.lcard *{position:absolute}.hud b{font-weight:400;line-height:1.05;white-space:nowrap;text-shadow:1px 1px 1px #000,0 0 2px #000}
.low1{left:50%;bottom:0;margin-left:-800px;transform-origin:50% 100%}.hud.top1,.hud.map1,.hud.mid{transform:scale(.9)}.top1{right:0;top:0;transform-origin:100% 0}.map1{right:0;bottom:0;transform-origin:100% 100%}.mid{left:50%;top:50%;margin:-600px 0 0 -800px}
.hud .off img{filter:grayscale(1) brightness(.45)}.low1 div>img{width:46px;height:46px}
.hud .stats{width:200px;height:156px;background:#0a1618e8;border:2px solid #5b4a28;display:grid;grid-template-columns:1fr 1fr;padding:12px 8px 8px 34px;color:#ccc;font:17px Spiegel}.hud .stats span{position:static}.hud .quest{width:60px;height:118px;background:#0a1618e8;border:2px solid #5b4a28;border-radius:0 6px 6px 0}.hud .quest img{width:42px!important;height:42px!important}
.hud .ally{box-shadow:0 0 0 3px #4b3d22}.hud .ally+s{left:-3px;top:58px;width:60px;height:9px;background:#3fbf4b;border:2px solid #0b0f10}.hud .feed{width:130px;height:40px;background:#1d4a77b0}.feed img{top:3px;left:6px}.feed img:last-child{left:76px}
.call{position:absolute;left:0;right:0;top:44px;display:flex;justify-content:center;align-items:center;gap:14px;color:#f0e6d2;font:400 26px Beaufort;text-shadow:0 0 4px #000}.call b{font-weight:400}
.hud .row{width:1600px;height:82px}.hud .row em{width:36px;height:36px;background:#04100f}.hud .row em img{width:36px;height:36px}.hud .row u{width:21px;height:21px;border-radius:50%;background:#0b0f10;box-shadow:0 0 0 1.5px #6b5a33;color:#e6e6e6;font-size:14.5px;line-height:21px;text-align:center;text-decoration:none}
.ls1{position:absolute;inset:0;background-size:cover;background-position:center}.ls2{position:absolute;left:50%;top:0;width:1920px;height:1440px;margin-left:-720px;transform:scale(.75);transform-origin:0 0}
.lcard{position:absolute;width:384px;height:680px}.sp1{left:24px;top:56px;width:336px;height:613px;overflow:hidden}.sp1 img{left:0;top:0;width:336px;height:613px;object-fit:cover}.low{left:24px;top:447px;width:336px;height:222px;background:linear-gradient(#0000,#02060ae8 38%,#02060a)}.lcard b{font-weight:400;text-shadow:1px 1px 1px #000,0 0 3px #000}
.tip0{position:absolute;left:0;right:0;top:701px;margin:0;text-align:center;color:#a09b8c;font:20px Spiegel}
.rift i{filter:blur(26px) brightness(.72) saturate(.9)}.rift.bright i{filter:blur(26px) brightness(1.7) saturate(.8)}.rift.dark i{filter:blur(26px) brightness(.28) saturate(.8)}

/* Locket: indistinguishable from League's own Hextech HUD (Beaufort numerals & titles, Spiegel labels, dark teal-obsidian surfaces, 1px antique-brass rims, square icon sockets). */
.hud .hx,.hud .hx b,.lcard .say{font-variant-numeric:tabular-nums;color:#f0e6d2;text-shadow:1px 1px 1px #000,0 0 3px #000d}
.hud .cv{width:184px;height:75px;background:linear-gradient(180deg,#0b1b1ee8,#061114f2);border:1.5px solid #5b4a28;border-radius:2px;box-shadow:0 0 0 1px #01080ae0,inset 0 1px 0 #c8aa6e22,0 3px 8px #0009;}
.hud .hx{pointer-events:auto;cursor:grab;user-select:none;touch-action:none}.hud .cv{translate:var(--cv,0 0)}.hud .buy1{translate:var(--buy1,0 0)}.hud .cs{translate:var(--cs,0 0)}.hud .ld{translate:var(--ld,0 0)}.hud .due{translate:var(--due,0 0)}.hud .due.free{border-color:#c8aa6e}
.hud .hx:active{cursor:grabbing}
.hud .cv .mv{right:5px;top:5px;opacity:0;transition:opacity .12s}
.hud .cv.drag,.hud .cv:hover{border-color:#c8aa6e;box-shadow:0 0 0 1px #01080ae0,inset 0 0 8px #c8aa6e26,0 3px 8px #000a}
.hud .cv.drag .mv,.hud .cv:hover .mv{opacity:.85}
.hud .cv .cvg{left:47px;top:8px}.hud .cv svg{top:0;filter:drop-shadow(0 1px 1px #000c)}.hud .cv svg *{position:static}
.hud .lv{width:9px;height:9px;margin:-4.5px 0 0 -4.5px;border-radius:50%;background:#f0e6d2;border:1.5px solid #061214;box-shadow:0 0 0 1.5px #c8aa6e,0 1px 3px #000}
.hud .t12{left:0;right:0;bottom:7px;font:600 max(14.5px,13.5px/var(--u))/1.1 Spiegel,sans-serif;color:#e6dec8;text-align:center;letter-spacing:.15px}.hud .t12 *{position:static}.hud .t12 em{font-style:normal}.hud .t12 .up{color:#78dbd0}.hud .t12 .dn{color:#e68576}.hud .t12 b{font-family:Beaufort;color:#f0e6d2}
.hud .buy1{height:31px;padding:0 10px 0 5px;background:linear-gradient(180deg,#0b1b1ef0,#061114f5);border:1.5px solid #5b4a28;border-radius:2px 2px 0 0;box-shadow:0 0 0 1px #01080ae0,inset 0 1px 0 #c8aa6e22;display:flex;align-items:center;gap:6px}
.hud .buy1.ready{border-color:#c8aa6e;background:linear-gradient(180deg,#152523f2,#081517f5);box-shadow:0 0 0 1px #01080ae0,inset 0 0 8px #c8aa6e30}
.hud .buy1 *{position:static}.hud .buy1>img{width:21px;height:21px;border-radius:0;border:1px solid #5b4a28;box-shadow:0 0 2px #000}.hud .buy1 b{font:400 max(16.5px,14.5px/var(--u))/1 Beaufort,serif;color:#fff;letter-spacing:.3px}.hud .buy1 .rdy{color:#f0e6d2;font-size:max(15px,13.5px/var(--u));letter-spacing:.5px;text-transform:uppercase}
.hud .buy1 s{width:1px;height:17px;background:#5b4a28;margin:0 5px}
.hud .cs{font:400 max(14.5px,13px/var(--u))/1.05 Beaufort,serif;width:48px;text-align:center}.hud .cs.up{color:#68ccb4}.hud .cs.dn{color:#df6c5a}
.hud .ah img{width:20px;height:20px;border:1px solid #5b4a28;box-shadow:0 0 2px #000}
.hud .ld{width:0;height:0}.hud .ld .ln{height:2.5px;top:-1px;box-shadow:0 0 0 1px #02080acc}.hud .ld .ln.us{background:linear-gradient(270deg,#2c7cc0,#5db0f5)}.hud .ld .ln.them{background:linear-gradient(90deg,#b82e20,#ec5b49)}
.hud .ld .mid1{left:-3px;top:-3px;width:6px;height:6px;background:#8c6f39;border:1px solid #040a0c;transform:rotate(45deg)}.hud .ld b{top:-7.5px;font:400 max(14px,12.5px/var(--u))/1 Beaufort,serif}.hud .ld b.us{color:#8cc4f7}.hud .ld b.them{color:#f28879}
.shade{left:24px;top:330px;width:336px;height:172px;background:linear-gradient(#0000,#02060ad8 58%,#02060a00)}
.lcard .say{left:34px;width:316px;bottom:196px;text-align:center;display:flex;flex-direction:column;align-items:center;gap:2px}.lcard .say *{position:static}
.lcard .say>b{display:flex;align-items:center;justify-content:center;gap:6px;font:400 18.5px/23px Beaufort,serif;color:#f0e6d2;letter-spacing:.4px}
.lcard .say>span{color:#a09b8c;font:400 15.5px/20px Spiegel,sans-serif;text-shadow:1px 1px 1px #000,0 0 3px #000}
.lcard .say .rule{width:148px;height:1px;margin:5px 0 6px;background:linear-gradient(90deg,#0000,#6b5a33,#0000)}
.lcard .say p{margin:0;display:flex;align-items:center;justify-content:center;flex-wrap:wrap;gap:5px;font:600 17px/28px Spiegel,sans-serif;color:#f0e6d2}
.lcard .ab1{position:relative!important;display:inline-block;width:28px;height:28px;margin:0 2px;vertical-align:middle}.lcard .ab1 img{width:28px;height:28px;border-radius:0;display:block;border:1px solid #6b5a33;box-shadow:0 1px 4px #000c}
.lcard .ab1 b{position:absolute!important;left:-1px;bottom:-1px;background:#081214;border:1px solid #6b5a33;color:#f0e6d2;font:400 11px/12px Beaufort,serif;padding:0 3px;text-shadow:none}
.hud .due{right:180px;top:39px;height:26px;background:linear-gradient(180deg,#061215f2,#08171be6);border:1px solid #5b4a28;border-top-color:#3a2f1b;border-radius:0 0 3px 3px;box-shadow:0 2px 5px #000a;display:flex;align-items:center;white-space:nowrap}
.hud .due *{position:static}.hud .due span{display:flex;align-items:center;gap:6px;box-sizing:border-box;width:74px;padding-left:11px;border-left:1px solid #5b4a2877}.hud .due span:first-child{border-color:#0000}
.hud .due img{width:18px;height:18px;filter:drop-shadow(0 1px 1px #000)}.hud .due b{font:400 15px/1 Beaufort,serif;color:#c8c3b5;letter-spacing:.3px}
.hud .due .inh{width:18px;height:18px;background:url(${INHIB}) center/20px #6db4f7;background-blend-mode:multiply;-webkit-mask:url(${INHIB}) center/20px;mask:url(${INHIB}) center/20px;filter:brightness(1.25)}.hud .due .red .inh{background-color:#ff6a55}.hud .due .us,.hud .due .us b{color:#8cc4f7}.hud .due .them,.hud .due .them b{color:#f28879}
.hud .due .now img{filter:drop-shadow(0 0 3px #f0d87866) brightness(1.1)}.hud .due .now b{color:#f0d878}
</style>`);
// Where a mark was dragged to is a variable on the page, so it stays there on every screen. The gold leads move together.
(()=>{let d=null;const root=document.documentElement.style,mark=e=>{const el=e.target.closest?.('.hud .hx');return el&&{el,k:'--'+['cv','buy1','cs','ld','due'].find(c=>el.classList.contains(c))}},cl=(v,a,b)=>Math.max(a,Math.min(Math.max(a,b),v));
addEventListener('pointerdown',e=>{const m=mark(e);if(!m||e.button)return;const r=m.el.getBoundingClientRect(),g=m.el.closest('.game').getBoundingClientRect(),[x,y]=(root.getPropertyValue(m.k)||'0 0').split(' ').map(parseFloat);d={...m,x,y,x0:e.clientX,y0:e.clientY,u:m.el.closest('.hud').getBoundingClientRect().width/1600||.9,r,g};e.preventDefault()});
addEventListener('pointermove',e=>{if(!d)return;const dx=cl(e.clientX-d.x0,d.g.left-d.r.left,d.g.right-d.r.right),dy=cl(e.clientY-d.y0,d.g.top-d.r.top,d.g.bottom-d.r.bottom);root.setProperty(d.k,`${d.x+dx/d.u}px ${d.y+dy/d.u}px`)});
addEventListener('pointerup',()=>{d=null});
const reset=e=>{const m=mark(e);if(!m)return;e.preventDefault();root.removeProperty(m.k)};
addEventListener('dblclick',reset);addEventListener('contextmenu',reset)})();
