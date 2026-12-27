// What hexlite shows over the game, on a copy of League's HUD: Riot's own layout data and art, and for what that lacks (teammates, buffs, stats, the quest slot, announcements) places measured on frames of real 2026 games.
// Everything with class "hx" is hexlite, in Barlow and the app's own shapes. Why each mark is there: docs/OVERLAYS.md.
window.OVER=({F,cdn,name,tall,item,crest,curve})=>{
const LG='https://raw.communitydragon.org/latest/game/assets/',H='ux/lol/clarity_hudatlas.png',pic=(f,z)=>`<img alt="" style="width:${z}px;height:${z}px" src="${cdn+F.patch}/img/${f}">`;
// A piece of League's art: source rectangle [x,y,x2,y2] drawn at [x,y,w,h]. Text takes League's point sizes.
const art=(f,[a,b,c,d],[x,y,w=c-a,h=d-b],cls='',st='')=>`<i class="${cls}" style="left:${x}px;top:${y}px;width:${w}px;height:${h}px;background:url(${LG+f}) ${-a*w/(c-a)}px ${-b*h/(d-b)}px/${({[H]:1024})[f]||0?1024*w/(c-a)+'px':'auto'};${st}"></i>`;
const box=(x,y,inner,cls='',st='')=>`<div class="${cls}" style="left:${x}px;top:${y}px;${st}">${inner}</div>`;
const txt=(x,y,w,t,pt,col,o={})=>`<b class="${o.cls||''}" style="left:${x}px;top:${y}px;width:${w}px;font-size:${(pt*4/3).toFixed(1)}px;color:${col};text-align:${o.a||'center'};${o.ol?'text-shadow:0 0 1px #000,1px 0 1px #000,-1px 0 1px #000,0 1px 1px #000,0 -1px 1px #000,1px 1px 1px #000':''};${o.st||''}">${t}</b>`;
const CREAM='#f0e6d2',SCORE='#fff88c',GREY='#cccccc',TEAL='#a0cecc',GOLD='#fff799',BLUE='#4fa1ea',RED='#e73f2c',many=n=>Math.abs(n).toLocaleString('en-US');

// ---- hexlite's marks ----
// What there is to say. Every number is an example.
const SAY={level:6,next:{item:3118,has:850,cost:1500},cs:9,skill:3,due:[['Dragon','3 min'],['Herald','4 min']]};
// The app's own curve, small: high where you're stronger. The dot is your level now, and the words are where it turns.
const fight=(me=103,foe=238)=>{const c=curve(me,foe),W=140,h=30,t=c.turns.find(t=>t>SAY.level),most=Math.max(...c.soft.map(Math.abs))||1,X=l=>(l-1)/17*W,Y=v=>h/2-(h/2-3)*v/most,at=l=>c.soft[(l-1)*2],pts=c.soft.map((v,i)=>[X(1+i/2),Y(v)]),hue=v=>v>.12?'#6fd08c':v<-.12?'#ff7b6b':'#c3c7cc',now=at(SAY.level);
  // One colour for each stretch, a dark edge under all of it.
  const d=a=>'M'+a.map(p=>p.map(n=>n.toFixed(1))).join('L');let runs=[],was='';pts.forEach((p,i)=>{const k=hue(c.soft[i]/most);if(k!=was){runs.push([k,i?[pts[i-1]]:[]]);was=k}runs.at(-1)[1].push(p)});
  return box(300,t?974:990,`<svg width="${W}" height="${h}"><path d="${d(pts)}" fill="none" stroke="#101214" stroke-opacity=".8" stroke-width="6" stroke-linecap="round" stroke-linejoin="round"/>${runs.map(([k,a])=>`<path d="${d(a)}" fill="none" stroke="${k}" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"/>`).join('')}<circle cx="${X(SAY.level)}" cy="${Y(now)}" r="6" fill="#f3f4f5" stroke="#101214" stroke-width="2"/></svg>${t?`<b class="t12" style="top:${h+4}px">${(v=>v>0?'Strong':'Careful')(Math.abs(now/most)>.12?now:at(t))} ${Math.abs(now/most)>.12?'until':'from'} level ${t}</b>`:''}`,'hx cv')};
// The button to press. League's own button stays as it is, and so do the others.
const skill=x=>box(x+1,996,'','hx ring');
// What you're saving for, where it will go: how far along you are, and the gold still missing.
const next=(x,y)=>box(x,y,`${item(SAY.next.item)}<b class="t13">${many(SAY.next.cost-SAY.next.has)}</b><i class="bar"><i style="width:${100*SAY.next.has/SAY.next.cost}%"></i></i>`,'hx nx');
// Minions against your usual, under League's own number in your row. Only from 5 away: nearer than that there's nothing to say.
const cs=()=>box(367,52,`${SAY.cs>0?'+':'−'}${many(SAY.cs)}`,'hx cs '+(SAY.cs>0?'up':'dn'));
// For junglers: the next two of dragon, Elder, grubs, herald and baron, under League's kills and your own score, so the four make a block. Whole minutes until the last one, then seconds, then "up" on a thin line.
// League's minimap only says "2m+" until two minutes are left, too late to plan a clear around. Blue, red and the other camps are League's own numbers on the minimap.
const timers=()=>`<div class="hx due">${SAY.due.map(([n,t])=>`<span class="${t=='up'?'now':''}">${n} <b>${t}</b></span>`).join('')}</div>`;
// Gold in items, under each lane and under the team's score: the line grows towards whoever is ahead.
const lead=(n,y,most)=>{if(!n)return'';const w=Math.max(6,Math.abs(n)/most*76),l=n>0;return box(800,y,`<i class="ln" style="${l?'right':'left'}:0;width:${w}px;background:${l?BLUE:RED}"></i><i class="mid1"></i><b style="${l?'right':'left'}:${w+6}px;color:${l?'#8cc4f7':'#ff8a78'}">${many(n)}</b>`,'hx ld')};
const key=(f,k)=>`<span class="ab1"><img alt="" src="${cdn+F.patch}/img/spell/${f}"><b>${k}</b></span>`;
const card=(r,say,tip)=>`<div class="hx say">${tip?`<p class="last">Hold ${key(F.guides[103].icons[2][1],'E')} until ${key('ZedW.png','W')} is used</p>`:''}<b>${crest(r,34)}${r}</b><span>${say}</span></div>`;

// ---- League's loading screen ----
const US=[[266,'Gold III',[4,12],8010,'Aatrox main'],[64,'Silver I',[4,11],8010,'Lost last 3'],[103,'Gold II',[4,14],8112,'Ahri main'],[222,'Platinum IV',[4,7],8008,'Won last 4'],[412,'Gold IV',[4,14],8439,'Rarely plays this']];
const THEM=[[122,'Gold I',[4,6],8010,'Only plays Darius'],[254,'Platinum III',[4,11],8010,'Vi main'],[238,'Emerald IV',[4,14],8112,'Only plays Zed'],[51,'Gold II',[4,7],8021,'Won 48% of 25'],[267,'Unranked',[4,3],8214,'First game on Nami']];
const FR={Gold:[8,[480,25,894,773],[13,37,356,643]],Silver:[8,[21,25,435,772],[13,37,356,642]],Platinum:[12,[34,32,464,782],[7,36,369,643]],Emerald:[12,[494,25,923,783],[7,30,368,650]],Unranked:[6,[541,49,937,764],[22,54,342,617]]};
const load=([c,r,ss,k,fact],i,y,tip)=>{const[a,src,at]=FR[r.split(' ')[0]],f=`ux/loadingscreen/loadingscreen_frames_atlas${a}.png`,z=1024*at[2]/(src[2]-src[0]),sp=(j,x)=>`<img alt="" style="left:${x}px;top:561px" width="35" src="${cdn+F.patch}/img/spell/${F.spells[ss[j]][1]}">`;
 return`<div class="lcard" style="left:${-12+i*390}px;top:${y}px"><div class="sp1">${tall(c)}</div><i class="hx shade"></i><i class="low"></i>${art(f,src,at,'',`background-size:${z}px auto`)}
 ${txt(35,498,314,name(c),18,CREAM)}<img alt="" width="64" style="left:158px;top:547px;border-radius:50%" src="${cdn+F.patch}/img/profileicon/${[588,29,4568,3543,685][i]}.png">${sp(0,259)}${sp(1,302)}<img alt="" width="40" style="left:47px;top:559px" src="${cdn}img/${F.runes[k][1]}">${card(r,fact,tip)}</div>`};

// ---- League's scoreboard ----
// blue, red: champion, level, kills, creep score, items
const ROWS=[[266,7,'1/1/0',61,[1055,3133,1001],122,7,'1/1/0',66,[1055,3044,1036]],[64,6,'1/2/1',38,[3134,1001],254,6,'2/0/0',44,[3044,1001,1036,1036]],[103,6,'1/0/1',52,[1056,3802,1001,2003],238,6,'0/1/0',46,[1055,3134,2003]],[222,6,'0/1/1',55,[1055,1037,1001],51,6,'1/0/0',60,[1055,1037,1001,1036]],[412,5,'0/0/2',8,[3067,1001],267,5,'0/1/1',6,[1001,1028]]];
const worth=a=>a.reduce((t,i)=>t+(F.items[i]?.[1]||0),0);
const SB='ux/scoreboard/scoreboardatlas.png',board=()=>{const d=ROWS.map(r=>worth(r[4])-worth(r[9])),all=d.reduce((a,x)=>a+x,0),most=Math.max(1000,...[all,...d].map(Math.abs));
 const half=(x,[c,l,k,cs,its],ss)=>`${ss.map((s,i)=>`<img alt="" width="28" style="left:${x+44}px;top:${12+i*30}px" src="${cdn+F.patch}/img/spell/${F.spells[s][1]}">`).join('')}<img alt="" width="56" style="left:${x+112}px;top:13px;border-radius:50%;box-shadow:0 0 0 2px #4b3d22" src="${cdn+F.patch}/img/champion/${F.champs[c][1]}.png"><u style="left:${x+148}px;top:49px">${l}</u>${txt(x+200,29,48,cs,13,SCORE)}${txt(x+256,29,80,k,13,GREY)}${[0,1,2,3,4,5,6].map(i=>`<em style="left:${x+360+i*38}px;top:27px">${i==6?item(3340):its[i]?item(its[i]):''}</em>`).join('')}`;
 return`<div class="hud mid"><i style="left:156px;top:262px;width:1286px;height:517px;background:url(${LG+SB}) ${-6*1286/1124}px ${-23*517/452}px/${2048*1286/1124}px ${512*517/452}px"></i>${txt(726,290,50,3,19,BLUE,{a:'right'})}${art(H,[935,305,955,324],[788,293,23,22])}${txt(824,290,51,4,19,RED,{a:'left'})}
 ${ROWS.map((r,i)=>box(0,347+i*82,`${i==2?art(SB,[1146,26,1664,99],[167,0,631,82],'','background-size:'+2048*631/518+'px auto'):''}${half(167,r.slice(0,5),US[i][2])}${half(766,r.slice(5),THEM[i][2])}${i==2?cs():''}`,'row')).join('')}
 ${lead(all,326,most)}${d.map((n,i)=>lead(n,347+i*82+78,most)).join('')}</div>`};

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
 ${box(1222,1062,box(9,14,pic('spell/SummonerTeleport.png',42)),'quest')}${art('ux/lol/clarity_hudatlasupdate.png',[9,416,259,586],[973,1030,258,178],'','background-size:'+1024*258/250+'px auto')}${(jg?[3044,1001,1036,1036]:[1056,3802,1001,2003]).map((x,i)=>box(...slot(i),item(x))).join('')}${txt(1021,1080,14,1,13,'#fff',{ol:1})}${box(1155,1057,item(3340).replace('<img','<img style="width:38px;height:38px"'))}${art(H,[6,603,204,636],[986,1161,163,27])}${txt(1042,1161,66,'850',20,GOLD)}</div>
 <div class="hud top1">${art(H,[720,486,1019,531],[1125,-1,475,38],'','background-size:'+1024*475/299+'px '+1024*38/45+'px;background-position:'+-720*475/299+'px '+-486*38/45+'px')}${txt(1188,8,29,3,14,BLUE,{a:'right'})}${art(H,[912,309,935,324],[1220,11,19,13],'','background-size:845px auto;background-position:-753px -255px')}${txt(1242,8,29,4,14,RED,{a:'left'})}${art(H,[935,305,955,324],[1301,9,15,17],'','background-size:768px auto;background-position:-701px -229px')}${txt(1321,8,81,'1/0/1',13,GREY,{a:'left'})}${art(H,[978,302,999,327],[1426,9,16,20],'','background-size:780px auto;background-position:-745px -230px')}${txt(1447,8,35,52,13,SCORE,{a:'left'})}${art(H,[897,448,917,466],[1509,9])}${txt(1534,8,51,when=='fight'?'21:40':jg?'11:20':'8:12',12,GREY,{a:'left'})}${txt(1430,40,160,'FPS: 144 &nbsp; 22 ms',10,GREY,{a:'right'})}
 ${when=='fight'?`<div class="feed" style="left:1470px;top:180px">${face(103,34)}${art(H,[935,305,955,324],[50,12,16,16])}${face(238,34)}</div>`:''}</div>
 <div class="hud map1"><img alt="" style="left:1309px;top:907px;width:274px;height:274px;background:#05080a;filter:brightness(.8)" src="${LG}maps/info/map11/2dlevelminimap_base_baron1.png">${art(H,[35,90,345,401],[1290,889])}${jg?CAMPS.map(([x,y,t])=>txt(1309+274*x-25,907+274*y-8,50,t,11,'#fff',{ol:1})).join(''):txt(1480,1080,50,when=='fight'?'0:41':'2m+',11,'#fff',{ol:1})}${[266,jg?103:64,222,412].map((c,i)=>box(1313+71*i,815,face(c,54,'ally')+'<s></s>')).join('')}</div>
 ${when=='fight'?`<div class="call">${face(103,48)}<b>Enemy slain</b>${face(238,48)}</div>`:''}`};
// Which marks each moment has. After 14:00, and so in most fights, only the one inside League's own inventory is left.
const marks=when=>`<div class="hud low1">${when=='lane'||when=='up'?fight():when=='jungle'?fight(254,64):''}${when=='up'?skill(bx[SAY.skill]):''}${next(...slot(4))}</div>${when=='jungle'?`<div class="hud top1">${timers()}</div>`:''}`;
const over=(when,ground='')=>when=='load'?`<div class="ls1" style="background-image:url(${LG}ux/loadingscreen/srbackground.png)"><div class="ls2">${US.map((x,i)=>load(x,i,37)).join('')}<p class="tip0">Wards placed in the river help you see the enemy jungler coming.</p>${THEM.map((x,i)=>load(x,i,740,i==2)).join('')}</div></div>`
:`<div class="rift ${ground}"><i style="background-image:url(${LG}maps/info/map11/grasstint.png)"></i></div>${when=='tab'?board():''}${league(when,when=='up')}${marks(when)}`;
return over};
document.head.insertAdjacentHTML('beforeend',`<style>
@font-face{font-family:Beaufort;src:url(https://raw.communitydragon.org/latest/game/assets/ux/fonts/beaufortforlol-bold.otf)}@font-face{font-family:Spiegel;src:url(https://raw.communitydragon.org/latest/game/assets/ux/fonts/spiegel-regular.otf)}
/* League places its HUD on a 1600x1200 grid. --u is that grid's size on a 1080p screen: height/1200 times League's HUD scale (1 by default). */
#win.game{--u:.9;font-family:Beaufort;font-weight:400}.hud{position:absolute;width:1600px;height:1200px;transform:scale(var(--u));pointer-events:none}.hud *,.lcard *{position:absolute}.hud b{font-weight:400;line-height:1.05;white-space:nowrap;text-shadow:1px 1px 1px #000,0 0 2px #000}
.low1{left:50%;bottom:0;margin-left:-800px;transform-origin:50% 100%}.hud.top1,.hud.map1{transform:scale(.9)}.top1{right:0;top:0;transform-origin:100% 0}.map1{right:0;bottom:0;transform-origin:100% 100%}.mid{left:50%;top:50%;margin:-600px 0 0 -800px}
.hud .off img{filter:grayscale(1) brightness(.45)}.low1 div>img{width:46px;height:46px}
.hud .stats{width:200px;height:156px;background:#0a1618e8;border:2px solid #5b4a28;display:grid;grid-template-columns:1fr 1fr;padding:12px 8px 8px 34px;color:#ccc;font:17px Spiegel}.hud .stats span{position:static}.hud .quest{width:60px;height:118px;background:#0a1618e8;border:2px solid #5b4a28;border-radius:0 6px 6px 0}.hud .quest img{width:42px!important;height:42px!important}
.hud .ally{box-shadow:0 0 0 3px #4b3d22}.hud .ally+s{left:-3px;top:58px;width:60px;height:9px;background:#3fbf4b;border:2px solid #0b0f10}.hud .feed{width:130px;height:40px;background:#1d4a77b0}.feed img{top:3px;left:6px}.feed img:last-child{left:76px}
.call{position:absolute;left:0;right:0;top:44px;display:flex;justify-content:center;align-items:center;gap:14px;color:#f0e6d2;font:400 26px Beaufort;text-shadow:0 0 4px #000}.call b{font-weight:400}
.hud .row{width:1600px;height:82px}.hud .row em{width:36px;height:36px;background:#04100f}.hud .row em img{width:36px;height:36px}.hud .row u{width:21px;height:21px;border-radius:50%;background:#0b0f10;box-shadow:0 0 0 1.5px #6b5a33;color:#e6e6e6;font-size:14.5px;line-height:21px;text-align:center;text-decoration:none}
.ls1{position:absolute;inset:0;background-size:cover;background-position:center}.ls2{position:absolute;left:50%;top:0;width:1920px;height:1440px;margin-left:-720px;transform:scale(.75);transform-origin:0 0}
.lcard{position:absolute;width:384px;height:680px}.sp1{left:24px;top:56px;width:336px;height:613px;overflow:hidden}.sp1 img{left:0;top:0;width:336px;height:613px;object-fit:cover}.low{left:24px;top:447px;width:336px;height:222px;background:linear-gradient(#0000,#02060ae8 38%,#02060a)}.lcard b{font-weight:400;text-shadow:1px 1px 1px #000,0 0 3px #000}
.tip0{position:absolute;left:0;right:0;top:704px;margin:0;text-align:center;color:#a09b8c;font:20px Spiegel}
.rift i{filter:blur(26px) brightness(.72) saturate(.9)}.rift.bright i{filter:blur(26px) brightness(1.7) saturate(.8)}.rift.dark i{filter:blur(26px) brightness(.28) saturate(.8)}

/* hexlite: Barlow, white, and one thin line in the theme's own light. Dark edges keep it readable on anything; there is no box. */
.hud .hx,.hud .hx b,.lcard .say,.lcard .say *{font-family:Barlow;font-weight:600;font-variant-numeric:tabular-nums}
.hud .hx,.hud .hx b,.lcard .say{color:#f3f4f5;text-shadow:0 0 1px #000,0 0 2px #000,0 0 2px #000c,0 1px 4px #000a}
.hud .cv svg{left:0;top:0;overflow:visible}.hud .cv svg *{position:static}.hud .cv{width:140px}.hud .t12{right:0;font-size:max(17px,15px/var(--u));text-align:right}
.hud .ring{width:56px;height:54px;border-radius:9px;box-shadow:0 0 0 1.5px #101214,inset 0 0 0 3.5px var(--light),inset 0 0 0 5px #101214}
.hud .nx{width:46px;height:46px}.hud .nx img{width:46px;height:46px;border-radius:6px;opacity:.5}.hud .t13{font-size:max(17px,15px/var(--u));left:-20px;width:86px;text-align:center;bottom:9px}
.hud .bar{left:2px;right:2px;bottom:2px;height:6px;border-radius:3px;background:#5b6067;box-shadow:0 0 0 1.5px #101214}.hud .bar i{left:0;top:0;height:6px;border-radius:3px;background:var(--light)}
.hud .cs{font-size:max(17px,15px/var(--u));line-height:1.05;width:48px;text-align:center}.hud .up{color:#6fd08c}.hud .dn{color:#ff7b6b}
.hud .ld{width:0;height:0}.hud .ld .ln{height:4px;top:-2px;border-radius:2px;box-shadow:0 0 0 1px #000a}.hud .ld .mid1{left:-1px;top:-5px;width:2px;height:10px;border-radius:1px;background:#f3f4f5;box-shadow:0 0 0 1px #000a}.hud .ld b{top:-9px;font-size:max(17px,15px/var(--u))}
.shade{left:24px;top:300px;width:336px;height:240px;background:linear-gradient(#0000,#02060ac8 60%,#02060a00)}
.lcard .say{left:30px;width:324px;bottom:190px;text-align:center}.lcard .say *{position:static}.lcard .say>*{display:flex;justify-content:center;align-items:center;gap:7px}.lcard .say>b{font-size:25px;line-height:34px}.lcard .say>span{color:#c3c7cc;font-size:19px;line-height:24px;font-weight:500!important}.lcard .say p{margin:0;font-size:23px;line-height:42px}.lcard .say p.last{margin-bottom:14px}
.lcard .ab1{position:relative;display:inline-block;width:36px;height:36px;margin:0 6px 0 1px}.lcard .ab1 img{width:36px;height:36px;border-radius:7px;display:block;box-shadow:0 0 0 1.5px #ffffff59,0 0 6px #000}.lcard .ab1 b{position:absolute;right:-6px;bottom:-5px;background:var(--light);color:#141517;font-size:14px;line-height:17px;border-radius:4px;padding:0 5px;text-shadow:none}
.hud .due{left:1160px;top:39px;display:grid;grid-template-columns:122px 122px;gap:14px;white-space:nowrap;font-size:17px;line-height:20px}.hud .due *{position:static}.hud .due span{color:#a3a6a9;justify-self:start}.hud .due span:first-child{justify-self:end}.hud .due span:only-child{grid-column:1/3;justify-self:center}.hud .due b{color:#ccc}.hud .due .now{box-shadow:0 3px 0 -1px var(--light),0 4px 0 #1014}.hud .due .now b{color:var(--light)}
</style>`);
