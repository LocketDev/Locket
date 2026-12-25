// Matchup drawings: their ability, your answer, what it gets you. Needs scenes.js.
// answers(me, foe) picks what to show, most useful first. duel(a, p) gives the same three basic marks as marks().
const TONE={answer:'#7fc4ff',wait:'#f3ca62',in:GOOD,out:BAD};

// ---- Which answer -------------------------------------------------------------------------------------------------
// me.tools: {key,use,shape,tint,cd,fly}. foe.threats: {key,is:[...],act,when,scene,back,extra}.
function answers(me,foe,most=3){
 const found=foe.threats.map((t,i)=>({t,i,all:options(me,foe,t)})),used=new Set,out=[];
 found.sort((a,b)=>b.all[0].score-a.all[0].score||a.i-b.i);
 for(const f of found){
  if(out.some(o=>o.t.key==f.t.key&&(f.all[0].plain||o.scene==f.all[0].scene)))continue;             // One row per ability, unless there's more to say.
  const a=f.all.find(o=>!o.tool||o.plain||!used.has(o.tool.key))??f.all[0];
  if(a.plain&&(f.t.extra||f.t.is.includes('nodash')&&out.length))continue;
  if(a.tool&&!a.plain)used.add(a.tool.key);
  out.push({...a,t:f.t,far:me.far,foeFar:foe.far});
 }
 return out.sort((a,b)=>b.score-a.score).slice(0,most);
}
const spell=s=>s.replace(/(^|\b[Yy]our |\b[Tt]heir |No )P\b/g,'$1passive').replace(/^passive/,'Passive');
function options(me,foe,t){
 const is=w=>t.is.includes(w),cc=is('cc'),K=t.key,out=[],only=t.key=='R';
 const worth=x=>(x.key!='R'||only)&&(cc||only||!t.back||x.cd<=t.back*2.2);                          // No long cooldown for a small poke.
 const own=(...uses)=>uses.flatMap(u=>me.tools.filter(x=>x.use==u)),one=(...u)=>own(...u).find(worth),basic=(...u)=>own(...u).find(x=>x.key!='R');
 const add=(scene,score,tone,head,say,tool,tool2)=>out.push({scene,score:score+(cc?4:0),tone,head,say:spell(say),tool,tool2});
 const poke=basic('poke'),aim=basic('catch')??basic('grab'),any=aim??own('catch','grab')[0];
 const defend=()=>{let x;
  if(x=one('shield'))add('shield',88,'answer','Shield it',`Your ${x.key} soaks up their ${K}`,x);
  if(!is('dash')&&t.fly&&(x=one('wall')))add('wall',87,'answer','Block it',`Your ${x.key} stops their ${K}`,x);
  if(x=one('parry'))add('parry',86,'answer','Parry it',cc?`Your ${x.key} stuns them instead`:`Their ${K} does nothing`,x);
  if(x=one('hop'))add('hop',84,'answer','Dodge it',`Your ${x.key} avoids their ${K}`,x);
  if(cc&&(x=one('free')))add('free',80,'answer','Shrug it off',`Your ${x.key} ignores their ${K}`,x);
  if(!cc&&!is('dash')&&(x=one('brace')))add('brace',78,'answer','Brace for it',`Your ${x.key} blocks their ${K}`,x)};
 const slowed=()=>{const x=one('push','grab','catch','slow');if(x&&!foe.far)add('holdoff',62,'answer','Hold them off',`Your ${x.key}, then step out`,x)};
 const kite=(say)=>{if(me.far&&!foe.far)add('range',58,'in','Hit from range',say)};
 let x;
 if(is('channel')){x=own('stop','push','grab','catch').sort((a,b)=>(a.key=='R')-(b.key=='R'))[0];if(x)add('cancel',90,'answer','Cancel it',`Your ${x.key} ends their ${K}`,x)}
 if(is('shot')||is('channel')&&!t.extra){
  defend();
  if(!is('aimed')){
   if(x=one('dash'))add('dash',66,'answer','Dash aside',`Save your ${x.key} for their ${K}`,x);
   if(aim&&aim.key!='P'&&t.back>=8&&aim.cd<=t.back*2.2)add('after',56,'in',`Sidestep, then ${aim.key}`,`Their ${K} is gone for ${t.back}s`,aim);
  }}
 if(is('dash')){
  if(cc)defend();
  if(!is('blink')&&!is('unstoppable')&&(x=one('field')))add('field',85,'answer','Stop the dash',`They can't ${K} into your ${x.key}`,x);
  if(!is('blink')&&!is('unstoppable')&&!is('fast')&&(x=one('stop')))add('stop',84,'answer','Stop the dash',`Your ${x.key} as they ${K}`,x);
  if(!is('unstoppable')&&(x=one('push')))add('push',76,'answer','Throw them off',`Your ${x.key} once they land`,x);
  if(x=one('grab','catch'))add('land',70,'answer','Catch the landing',`Your ${x.key} right after their ${K}`,x);
  if(me.far&&(x=one('dash')))add('retreat',64,'answer','Dash out, hit back',`Your ${x.key} after their ${K}`,x);
 }
 if(is('away')&&any)add('keep',75,'wait',`Hold your ${any.key}`,`Until their ${K} is used`,any);
 if(is('buff')){
  if(x=one('dodge'))add('miss',82,'answer','Make them miss',`Your ${x.key} dodges the hits`,x);
  if(x=one('parry'))add('miss',80,'answer','Parry the hit',`Your ${x.key} into their ${K}`,x);
  slowed();kite(`While their ${K} is up`)}
 if(is('big')){if(!is('unstoppable'))slowed();kite(t.when.startsWith(K)?`Stay out of reach in their ${K}`:'Stay out of reach until it ends')}
 if(is('around'))kite(`Stay out of their ${K}`);
 if(is('stacks')){kite(`Don't let them stack ${t.when.replace(/^\d+ /,'')}`);add('trade',54,'out','Hit, then step out',`Leave at ${t.when}`)}
 if(is('wall')){
  const p=me.tools.find(y=>y.use=='poke'&&y.fly),c=own('catch').find(y=>y.fly&&y.key!=p?.key);
  if(p&&c)add('bait',82,'wait','Bait the block',`${p.key} first, ${c.key} once their ${K} ends`,p,c);
  else if(c)add('hold',80,'wait',`Hold your ${c.key}`,`Until their ${K} is gone`,c);
  else if(poke&&!poke.fly&&me.casts)add('through',72,'answer','Hit through it',`Their ${K} can't block your ${poke.key}`,poke);
  else if(!me.far)add('walk',68,'in','Fight through it',`Their ${K} only stops shots`);
  else add('wait',70,'wait','Wait it out',`Their ${K} eats your shots`)}
 if(is('spellshield')){
  if(poke&&any&&poke.key!=any.key)add('pop',82,'wait','Pop the shield',`${poke.key} first, then ${any.key}`,poke,any);
  else if(any)add('hold',78,'wait',`Hold your ${any.key}`,`Until their ${K} is gone`,any);
  else if(K=='P')add('walk',66,'in','Break the shield','Any hit takes it down');
  else if(!me.casts)add('walk',66,'in','Attack through it',`Their ${K} only blocks abilities`)}
 if(is('parry')&&any)poke&&poke.key!=any.key?add('pop',84,'wait','Bait the parry',`Your ${any.key} only after their ${K}`,poke,any):add('hold',84,'wait',`Hold your ${any.key}`,`Until their ${K} is gone`,any);
 if(is('noattacks')){
  if(foe.name=='Jax'&&(x=own('parry')[0]))add('parryspin',90,'answer','Parry the stun','Jax gets stunned instead',x);
  const blind=t.scene.includes('daze'),c=poke??any;if(me.casts&&c)add('spells',76,'answer','Keep casting',blind?'Only your attacks miss':'Only attacks are dodged',c);
  else add('wait',74,'wait','Wait it out',blind?`Your attacks miss after their ${K}`:`Your attacks miss in their ${K}`)}
 if(is('gone')&&any)add('hold',76,'wait',`Hold your ${any.key}`,`Until their ${K} ends`,any);
 if(is('back')&&any)add('hold',78,'wait','Aim at the body',`Your ${any.key} where they snap back`,any);
 if(is('nodash')){const d=me.tools.find(y=>y.key!='R'&&['dash','catch','grab'].includes(y.use)&&['dash','leap','charge','recoil'].includes(y.shape));if(d)add('nodash',72,'wait','Keep your dash',`Your ${d.key} fails in their ${K}`,d)}
 out.sort((a,b)=>b.score-a.score);
 return[...out,plain(foe,t)];
}
// Nothing of yours helps: what to do about the ability itself.
function plain(foe,t){
 const[story,kind]=t.scene.split(' '),K=t.key,both=foe.threats.some(o=>o!=t&&o.key==K&&o.scene.startsWith('over')),make=(score,tone,head,say)=>({plain:true,scene:'marks',score,tone,head,say:spell(say)});
 if(story=='miss')return make(50,'in','Sidestep, go in',t.back?`Their ${K} is gone for ${t.back}s`:`Their ${K} missed`);
 if(story=='take')return make(48,'in','Take it, hit back',`Their ${K} is gone for ${t.back}s`);
 if(story=='used')return make(49,'in','Hit them now',t.back?`No ${K} for ${t.back}s`:`Their ${K} is used`);
 if(story=='over')return make(47,'wait','Wait, then go in',`Once their ${K} ends`);
 if(story=='barin')return make(46,'in','Go in','They overheat when it is full');
 if(story=='bar')return make(45,'out','Leave before it fills',t.when.startsWith('P')?'Their bar, not their health':`Their ${K} is ready then`);
 if(story=='stack')return make(46,'out','Step out in time',`At ${t.when}`);
 if(both)return make(40,'out','Step out',`While their ${K} is up`);
 if(SELF[kind]&&['shield','mist'].includes(kind))return make(42,'wait','Save your damage',`Their ${K} takes it now`);
 if(kind=='thorns')return make(44,'wait','Stop hitting',`Their ${K} hurts you back`);
 if(['hide','smoke'].includes(kind))return make(43,'out','Back off',`Their ${K} hides them`);
 if(kind=='clone'&&t.is.includes('away'))return make(43,'out','Watch the shadow',`They can swap to it after ${K}`);
 if(kind=='clone')return make(43,'wait','One is a fake',`Look before you use anything`);
 if(kind=='grow'||kind=='aura')return make(44,'out','Keep your distance',`Until their ${K} ends`);
 if(kind=='strike'||kind=='ready')return make(45,'out','Step out',`Their next hit in ${K} hurts`.replace(' in P',''));
 if(['cage','circle','mines','keg'].includes(kind))return make(45,'out','Stay off that spot',`Their ${K} is there`);
 if(kind=='bomb')return make(45,'out','Step away',`Their ${K} on you is about to blow`);
 return make(44,'out','Step out',`Their ${K} is ready`);
}

// ---- The drawings -------------------------------------------------------------------------------------------------
const duel=(()=>{
 const AT=46,foe=(x=FOE,y=Y,o)=>tok('foe',x,y,{edge:BAD,glow:1,...o}),me=(x,y,c,o)=>tok('me',x,y,{edge:c,glow:1,...o});
 const flip=m=>m.pts?{...m,pts:m.pts.map(([x,y])=>[W-x,y])}:{...m,x:W-m.x};                    // Yours go to the right.
 const ring=(x,on,c,p=0)=>on<=0?[]:SELF.shield({x,c,on,p});
 const guard=(x,on,c)=>on<=0?[]:[glow(x+R+4,Y,20,c,.7*on,28),moon(-x,Y,R+15,R+9,1.05,8,c,on),moon(-x,Y,R+15,R+8,.75,2.8,WHITE,.9*on)].map(m=>m.pts?{...m,pts:m.pts.map(([a,b])=>[-a,b])}:m);  // Held up in front of you.
 const thrust=(x0,x1,q,c)=>{if(q==null)return[];const f=1-cl(q*2-1),x=mix(x0,x1,cl(q*2.4));return[ribbon([[x0,Y],[x,Y]],2,9,c,.45*f),ribbon([[x0,Y],[x+6,Y]],5,.4,WHITE,f),glow(x,Y,13,c,f)]};
 const streaks=(x,y,d,c,a)=>[[-10,.7],[-2,1],[7,.8]].map(([h,k])=>ribbon([[x+d*(R-5),y+h],[x+d*(R+30*k),y+h]],5,.3,h==-2?lite(c,.5):c,a*.8));
 const dazed=(x,p,a,b,y=Y)=>p<a||p>b?[]:[0,1,2].map(i=>{const g=p*TAU*4+i*TAU/3;return spiky(x+Math.cos(g)*15,y-R-3+Math.sin(g)*3.6,5,2,4.6,g*1.5,'#ffd86b',cl((p-a)*25)*cl((b-p)*25))});
 const come=(k,p,a,b,to,y=Y)=>cast(k.shape,span(p,a,b),128,to,k.c,y);                                // Their shot, on its way to you.
 const when=(shape,a,e)=>REACH[shape]?a+(e-a)/.55:SPOT[shape]?a+(e-a)/.72:e;                         // Your shot arrives at e, whatever shape it is.
 const send=(k,p,a,e,to)=>{const q=span(p,a,when(k.shape,a,e));return q==null?[]:cast(k.shape,q,W-66,W-to,k.c,Y).map(flip)};
 const bolt=x=>[ribbon([[x,Y],[x-22,Y]],4.5,.3,'#ffe9b8',.6),lens(x,Y,13,5,WHITE,1,Math.PI)];
 const near=k=>!SHOT[k.shape]&&!REACH[k.shape]&&!SPOT[k.shape];
 const slam=(x,t,c)=>{const o=1-t,e=1-o*o*o;return[glow(x,Y,40,c,.8*o),sweep(x,Y,20+22*e,17+8*e,-2.6+e*2,.9+e*2,13*o+1,c,o),sweep(x,Y,21+22*e,18+8*e,-1.6+e*2,.9+e*2,4*o+.5,WHITE,o),oval(x,FLOOR+2,18+30*e,lite(c,.3),3*o+.3,o,5+8*e)]};
 // You use k on someone at x: thrown from where you stand, or by going there. Then you hit them: two shots, or up close.
 const use=(o,k,p,{a,e,x=FOE,pay,after=true,stay=AT,tone=TONE.answer,daze=true,y=Y})=>{
  const go=near(k),to=x-34,g=go?keys(p,[a,0],[e,1],[.88,1],[1,0]):o.far||!after?0:keys(p,[pay-.12,0],[pay,1],[.88,1],[1,0]);
  let mx=mix(stay,to,g),my=y,m=[];
  if(go&&p>=a&&p<=e){const f=(MOVE[k.shape]??MOVE.dash)(W-stay,W-to,(p-a)/(e-a),k.c);mx=W-f.x;my=f.y+(y-Y);m=f.m.map(flip);if(f.s!=null)return[...m,me(mx,my,tone,{s:f.s})]}
  if(go&&!MOVE[k.shape]){const t=span(p,e-.02,e+.14);if(t!=null)m.push(...slam(mix(mx,x,.5),t,k.c))}
  if(!go)m.push(...send(k,p,a,e,x-14));
  return[...m,...burst(x-10,Y,span(p,e,e+.13),k.c),me(mx,my,p<pay-.12?tone:GOOD),...daze?dazed(x,p,e+.02,.88):[],...after?hits(o,p,pay,x,go):[]];
 };
 const hits=(o,p,a,x,close)=>[a,a+.14].flatMap(t=>{if(!o.far||close)return burst(x-16,Y-2,span(p,t,t+.12),WHITE);const q=span(p,t-.08,t);return[...q==null?[]:[...bolt(mix(68,x-R,q))],...burst(x-R+5,Y-4,span(p,t,t+.10),WHITE)]});
 const pay=(o,p,a,{stay=AT,x=FOE,tone=TONE.answer,y=Y,a0}={})=>{const g=o.far?0:keys(p,[a-.12,0],[a,1],[.88,1],[1,0]);return[me(mix(stay,x-36,g),y,p<a-.12?tone:GOOD,a0),...hits(o,p,a,x)]};
 // They cross the lane to x, and walk back at the end.
 const rush=(k,p,to,{a=.10,b=.26,back=.88}={})=>{const kind=MOVE[k.shape]?k.shape:'dash',t=cl((p-a)/(b-a)),f=MOVE[kind](FOE,to,t,k.c),h=keys(p,[back,0],[1,1]);return{x:mix(f.x,FOE,h),m:[...f.m,foe(mix(f.x,FOE,h),f.y,{s:f.s??1})]}};
 const aura=(k,p,on,x=FOE)=>on<=0||k.shape=='daze'?[]:k.shape=='wall'?slab(x-38,on,k.c,p):SELF[k.shape]&&k.shape!='daze'?SELF[k.shape]({x,c:k.c,on,p}):ring(x,on,k.c,p);
 const zone=(x,r,h,c,on,p)=>[glow(x,FLOOR-2,r*1.2,c,.45*on,h*1.9),disc(x,FLOOR-2,r,c,.14*on,h),oval(x,FLOOR-2,r,c,2.6,on,h),...Array.from({length:9},(_,i)=>{const g=-p*TAU+i*TAU/9;return line([[x+Math.cos(g)*r*.80,FLOOR-2+Math.sin(g)*h*.80],[x+Math.cos(g)*r*.95,FLOOR-2+Math.sin(g)*h*.95]],2.2,lite(c,.4),on)}),...[0,1,2,3,4].map(i=>{const u=(p*3+i/5)%1;return bit(c,x+(rnd(i)-.5)*r*1.5,FLOOR-u*17,2.2,u*5,on*Math.sin(u*Math.PI)*.9)})];
 const F={
  marks:(o,p)=>marks(o.t.scene,p),
  wall:(o,p)=>{const on=keys(p,[.08,0],[.14,1],[.40,1],[.48,0]),k=o.mine;return[foe(),...come(o.them,p,.10,.34,SPOT[o.them.shape]?84:90),...k.shape=='wall'?slab(80,on,k.c,p):aura(k,p,on,AT),...burst(k.shape=='wall'?86:78,Y,span(p,.26,.38),o.them.c),...pay(o,p,.60)]},
  shield:(o,p)=>{const on=keys(p,[.06,0],[.12,1],[.27,1],[.34,0]),m=pay(o,p,.58);if(o.t.is.includes('dash')){const r=rush(o.them,p,88);return[...r.m,...ring(AT,on,o.mine.c,p),...burst(AT+18,Y,span(p,.26,.40),o.mine.c),...pay(o,p,.52,{x:88})]}return[foe(),...come(o.them,p,.08,.34,SPOT[o.them.shape]?AT:74),...ring(AT,on,o.mine.c,p),...burst(AT+16,Y,span(p,.26,.40),o.mine.c),...m]},
  parry:(o,p)=>{const on=keys(p,[.08,0],[.14,1],[.30,1],[.36,0]),cc=o.t.is.includes('cc'),dash=o.t.is.includes('dash'),x=dash?94:FOE,s=span(p,.33,.45);return[...dash?rush(o.them,p,94).m:[foe(),...come(o.them,p,.08,.34,SPOT[o.them.shape]?58:80)],...guard(AT,on,o.mine.c),...burst(AT+28,Y,span(p,.26,.38),WHITE),...thrust(AT+R,x-R,s,o.mine.c),...pay(o,p,.62,{x}),...cc?dazed(x,p,.40,.88):[]]},
  brace:(o,p)=>{const on=keys(p,[.08,0],[.14,1],[.42,1],[.50,0]);return[foe(),...come(o.them,p,.08,.36,SPOT[o.them.shape]?58:80),...guard(AT,on,o.mine.c),...burst(AT+30,Y,span(p,.26,.40),o.them.c),...pay(o,p,.62)]},
  hop:(o,p)=>{const k=o.mine.shape,on=keys(p,[.08,0],[.15,1],[.40,1],[.48,0]),dash=o.t.is.includes('dash'),x=dash?92:FOE,near=dash?rush(o.them,p,92).m:[foe(),...come(o.them,p,.10,.40,SPOT[o.them.shape]?AT:18,Y+7)];
   if(k=='pole'){const up=keys(p,[.08,0],[.16,1],[.38,1],[.48,0]);return[...near,...up>0&&p<.42?[glow(AT,FLOOR+2,20,o.mine.c,.7*up,7),ribbon([[AT,FLOOR+6],[AT,Y-22*up+R-4]],3,3,o.mine.c,up),line([[AT-.8,FLOOR+3],[AT-.8,Y-22*up+R]],1,WHITE,.8*up),...[0,1,2,3,4,5].map(i=>{const g=-Math.PI*(i+.5)/6,u=(p*9+rnd(i))%1;return bit(o.mine.c,AT+Math.cos(g)*(5+15*u),FLOOR+4+Math.sin(g)*12*Math.sin(u*Math.PI),2.4,g,up*(1-u))})]:[],disc(AT,FLOOR+4,14,'#000000',.3*up,4),...pay(o,p,.62,{x,y:Y-22*up})]}
   const under=k=='pool'?puddle(AT,o.mine.c,on,p):k=='mist'?SELF.mist({x:AT,c:o.mine.c,on:on*1.5,p}):[...on>0?[glow(AT,Y,R+8,o.mine.c,.35*on),oval(AT,Y,R,o.mine.c,1.6,.8*on),...[0,1,2,3,4].map(i=>{const g=p*TAU*2+i*TAU/5;return bit(o.mine.c,AT+Math.cos(g)*(R+3),Y+Math.sin(g)*(R+1),2.4,g,on)})]:[],...burst(AT,Y,span(p,.09,.22),o.mine.c),...burst(AT,Y,span(p,.42,.54),o.mine.c)];
   return[...near,...under,...pay(o,p,.62,{x,a0:{a:1-(k=='mist'?.45:.9)*on}})]},
  free:(o,p)=>{const dash=o.t.is.includes('dash'),x=dash?90:FOE,on=keys(p,[.10,0],[.18,1],[.40,1],[.50,0]);return[...dash?rush(o.them,p,90).m:[foe(),...come(o.them,p,.08,.32,SPOT[o.them.shape]?AT:72)],...on>0?SELF.ready({x:AT,c:o.mine.c,on,p}):[],...burst(AT,Y,span(p,.26,.42),o.mine.c),...burst(AT,Y,span(p,.31,.47),WHITE),...pay(o,p,.60,{x})]},
  dash:(o,p)=>{const k=o.mine,sh=MOVE[k.shape]?k.shape:'dash',t=cl((p-.12)/.14),end=78,h=keys(p,[.90,0],[1,1]),f=MOVE[sh](W-30,W-end,t,k.c),x=mix(W-f.x,30,h),lift=SPOT[o.them.shape]?0:keys(p,[.10,0],[.20,-21],[.34,-21],[.44,0]),y=Math.max(14,f.y+lift);
   const far=SPOT[o.them.shape],m=f.m.map(flip).map(m=>m.pts?{...m,pts:m.pts.map(([a,b])=>[a,b+lift])}:{...m,y:m.y+lift}),g=o.far?0:keys(p,[.48,0],[.58,1],[.88,1],[1,0]);
   return[foe(),...come(o.them,p,.08,.38,far?34:12,Y+7),...m,me(mix(x,114,g),y,p<.46?TONE.answer:GOOD,{s:f.s??1}),...hits({...o,far:o.far},p,.60,FOE)]},
  after:(o,p)=>{const wide=CLOSE.has(o.them.shape)||SPOT[o.them.shape],s=wide?keys(p,[.06,0],[.18,-18],[.32,-18],[.44,0]):0,y=wide?Y:Y+keys(p,[.06,0],[.16,-23],[.32,-23],[.42,0]),mx=AT+6+s;
   return[foe(),...come(o.them,p,.08,.34,wide?SPOT[o.them.shape]?68:66:12,Y+6),...use(o,o.mine,p,{a:.46,e:.58,pay:.72,stay:mx,y,tone:GOOD})]},
  field:(o,p)=>{const on=keys(p,[.02,0],[.10,1],[.80,1],[.92,0]),k=o.mine,r=rush(o.them,p,102,{b:.20}),stuck=k.shape!='mines';return[...zone(AT,62,13,k.c,on,p),...k.shape=='mines'?SPOT.mines({x1:88,c:k.c,t:p<.22?.5:cl(.7+(p-.22)*2)}):[],...r.m,...burst(92,Y,span(p,.20,.34),k.c),...dazed(r.x,p,.24,.62),...pay(o,p,.48,{x:102})]},
  stop:(o,p)=>{const k=o.mine,kind=MOVE[o.them.shape]?o.them.shape:'dash',t=cl((p-.12)/.16),x=p<.28?mix(FOE,112,ease(t)):mix(112,FOE,keys(p,[.88,0],[1,1])),y=p<.28?Y-(kind=='leap'?18:0)*Math.sin(t*Math.PI/2):Y-keys(p,[.28,kind=='leap'?18:0],[.34,24],[.46,0]);return[disc(x,FLOOR+4,14,'#000000',.35*cl((Y-y)/10),4),...p<.28?speed(x,FOE,o.them.c,t).map(m=>({...m,pts:m.pts.map(([a,b])=>[a,b+y-Y])})):[],...send(k,p,.10,.29,104),foe(x,y),me(AT,Y,TONE.answer),...burst(x,Y+4,span(p,.28,.40),k.c),...dazed(x,p,.46,.86),...hits({far:true},p,.62,x)]},
  push:(o,p)=>{const k=o.mine,r=rush(o.them,p,90,{b:.24,back:2}),t=keys(p,[.36,0],[.46,1]),x=mix(r.x,FOE,t),m=p<.36?r.m:[...t<1?streaks(x,Y,-1,k.c,1):[],foe(x)];
   return[...m,...SHOT[k.shape]||REACH[k.shape]||SPOT[k.shape]?send(k,p,.27,.36,80):burst(72,Y,span(p,.34,.48),k.c),...burst(80,Y,span(p,.35,.48),k.c),...pay({far:true},p,.62)]},
  land:(o,p)=>{const r=rush(o.them,p,112);return[...r.m,...use(o,o.mine,p,{a:.30,e:.42,x:112,pay:.58})]},
  retreat:(o,p)=>{const r=rush(o.them,p,98),k=o.mine,kind=['blink','leap'].includes(k.shape)?k.shape:'dash',t=cl((p-.30)/.12),x0=62,f=MOVE[kind](x0,26,t,k.c),x=mix(f.x,x0,keys(p,[.90,0],[1,1]));return[...r.m,...f.m,me(x,f.y,p<.46?TONE.answer:GOOD,{s:f.s??1}),...hits({far:true},p,.60,98)]},
  keep:(o,p)=>{const k=o.mine,held=p<.44||p>.95,sh=o.them.shape,clone=sh=='clone',from=clone?FOE:112,to=clone?110:FOE,g=keys(p,[.14,0],[.28,1],[.90,1],[1,0]),x=mix(from,to,g),t=span(p,.14,.28),y=['leap','swing'].includes(sh)&&t!=null?Y-20*Math.sin(t*Math.PI):Y,s=sh=='blink'&&t!=null?Math.max(.05,Math.abs(1-2*t)):1;
   return[...clone?[tok('foe',FOE,Y,{a:p>.14?.4:0}),...speed(x,FOE,o.them.c,t??0)]:t!=null&&sh!='blink'?streaks(x,y,-1,o.them.c,1):sh=='blink'&&t!=null?[...burst(from,Y,t,o.them.c),...burst(to,Y,t,o.them.c)]:[],foe(x,y,{s}),...held?hold(AT,p):[],...use(o,k,p,{a:.44,e:.56,x:clone?to:FOE,pay:.72,tone:held?TONE.wait:TONE.answer})]},
  hold:(o,p)=>{const on=keys(p,[0,1],[.40,1],[.48,0],[.94,0],[1,1]),sh=o.them.shape,held=p<.46||p>.95,use2=use(o,o.mine,p,{a:.48,e:.60,pay:.74,tone:held?TONE.wait:TONE.answer});
   if(sh=='fly'||sh=='pool'||sh=='pole'){const up=sh!='pool';return[...up?[disc(FOE,FLOOR+4,16-4*on,'#000000',.4,4),...sh=='fly'?[glow(FOE,FLOOR+2,20,o.them.c,.7*on,7),ribbon([[FOE,FLOOR+6],[FOE,Y-20*on+R-4]],3.4,5,o.them.c,on),line([[FOE-1,FLOOR+3],[FOE-1,Y-20*on+R]],1.2,WHITE,.8*on)]:[]]:puddle(FOE,o.them.c,on,p),foe(FOE,Y-(up?20*on:0),{a:up?1:1-.9*on}),...held?hold(AT,p):[],...use2]}
   if(sh=='back'){const x=keys(p,[0,104],[.30,104],[.42,FOE],[.92,FOE],[1,104]);return[foe(FOE,Y,{a:.35}),line([[x,Y],[FOE,Y]],2.5,o.them.c,x<FOE-2?.8:0),foe(x),...held?hold(AT,p):[],...use2]}
   return[...aura(o.them,p,on),foe(),...held?hold(AT,p):[],...use2]},
  bait:(o,p)=>{const on=keys(p,[.06,0],[.13,1],[.42,1],[.50,0]);return[foe(),...aura(o.them,p,on),...send(o.mine,p,.03,.18,o.them.shape=='wall'?104:122),...burst(o.them.shape=='wall'?106:124,Y,span(p,.18,.30),o.mine.c),...use(o,o.mine2,p,{a:.52,e:.64,pay:.76,tone:p<.50?TONE.wait:TONE.answer})]},
  pop:(o,p)=>{const on=keys(p,[0,1],[.24,1],[.32,0],[.94,0],[1,1]),k=o.mine;return[...aura(o.them,p,on),foe(),...near(k)?burst(128,Y,span(p,.14,.26),k.c):send(k,p,.05,.22,130),...burst(FOE-10,Y,span(p,.23,.38),o.them.c),...use(o,o.mine2,p,{a:.44,e:.56,pay:.72,tone:p<.40?TONE.wait:TONE.answer})]},
  through:(o,p)=>{const k=o.mine;return[...aura(o.them,p,keys(p,[0,1],[.92,1],[1,1])),foe(),me(AT,Y,TONE.answer),...o.them.shape=='daze'?SELF.daze({me:{x:AT,y:Y},c:o.them.c,on:1,p}):[],...[.06,.50].flatMap(a=>[...near(k)?[]:send(k,p,a,a+.18,FOE-6),...burst(FOE-8,Y,span(p,a+.18,a+.32),k.c)])]},
  spells:(o,p)=>F.through(o,p),
  walk:(o,p)=>{const g=keys(p,[.14,0],[.32,1],[.86,1],[1,0]),x=mix(AT,114,g);return[...o.them.shape=='wall'?slab(104,1,o.them.c,p):aura(o.them,p,1),foe(),me(o.far?AT:x,Y,GOOD),...hits(o,p,.38,FOE),...hits(o,p,.64,FOE)]},
  wait:(o,p)=>{const on=keys(p,[0,1],[.46,1],[.54,0],[.94,0],[1,1]),q=span(p,.03,.12),r=span(p,.12,.22),wall=o.them.shape=='wall',end=wall?100:120,back=mix(o.far?52:96,o.far?34:58,keys(p,[.20,0],[.32,1],[.54,1],[.62,0])),g=o.far?0:keys(p,[.54,0],[.62,1],[.90,1],[1,0]);return[...aura(o.them,p,on),foe(),...o.far?q==null?[]:[...bolt(mix(74,end,q))]:[],...r==null?[]:[lens(end-8*r,Y-22*r,12,4,WHITE,1-r,.9),spiky(end,Y,4,2*(1-r),9*(1-r),.4,WHITE,1-r)],me(o.far?back:mix(back,114,g),Y,p<.54?TONE.wait:GOOD),...o.them.shape=='daze'?SELF.daze({me:{x:o.far?back:mix(back,114,g),y:Y},c:o.them.c,on,p}):[],...hits(o,p,.70,FOE)]},
  parryspin:(o,p)=>{const t=span(p,.27,.40),on=keys(p,[.10,0],[.16,1],[.32,1],[.38,0]),x=mix(58,94,keys(p,[.46,0],[.56,1],[.88,1],[1,0])),q=span(p,.33,.45);return[...p<.28?SELF.spin({x:128,c:o.them.c,on:cl(p*12),p}):[],...t==null?[]:[glow(128,Y,60,o.them.c,.8*(1-t),32),oval(128,Y,R+38*ease(t),lite(o.them.c,.4),4*(1-t)+.5,1-t,R*.9+6*t),spiky(128,Y,9,R,R+20*ease(t),t,o.them.c,.7*(1-t))],foe(128),me(x,Y,p<.46?TONE.answer:GOOD),...guard(58,on,o.mine.c),...burst(86,Y,span(p,.28,.40),WHITE),...thrust(78,110,q,o.mine.c),...dazed(128,p,.38,.88),...hits({},p,.60,128)]},
  miss:(o,p)=>{const k=o.mine,blind=k.use=='dodge'&&SHOT[k.shape],on=keys(p,[0,0],[.08,1],[.52,1],[.60,0]),x=108-keys(p,[0,0],[.10,0],[.16,8],[.22,0],[.30,0],[.36,8],[.42,0]);const swing=a=>{const t=span(p,a,a+.12);return t==null?[]:[sweep(76,Y-6,24,20,TAU*(.62+.25*t),TAU*(.88+.25*t),8*(1-t)+1,o.them.c,1-t),sweep(76,Y-6,25,21,TAU*(.74+.25*t),TAU*(.88+.25*t),3,WHITE,1-t)]};
   return[...SELF.ready({x,c:o.them.c,on:keys(p,[0,1],[.46,1],[.54,0],[.94,0],[1,1]),p}),foe(x),...blind?[...send(k,p,.01,.10,96),...on>0?[disc(x,Y,R,'#000000',.5*on),...[0,1,2].map(i=>{const g=p*TAU*3+i*TAU/3;return spiky(x+Math.cos(g)*15,Y-R+Math.sin(g)*4,5,1.8,4.4,g,k.c,on)})]:[]]:SELF[k.shape]&&k.shape!='mist'?SELF[k.shape]({x:52,c:k.c,on,p}):k.shape=='mist'?SELF.mist({x:52,c:k.c,on:on*1.3,p}):guard(52,on,k.c),me(52,Y,p<.56?TONE.answer:GOOD),...swing(.14),...swing(.34),...hits({far:o.far},p,.66,108)]},
  holdoff:(o,p)=>{const g=keys(p,[.02,0],[.24,1],[.88,1],[1,0]),x=mix(FOE,near(o.mine)?104:112,g),out=keys(p,[.46,0],[.60,1],[.90,1],[1,0]),k=o.mine,kk=near(k)?{...k,shape:'orb'}:k,s=span(p,.27,.44);return[...SELF.ready({x,c:o.them.c,on:1,p}),foe(x),...near(k)?s==null?[]:slam(70+10*s,s,k.c):send(kk,p,.18,.30,x-14),...burst(x-14,Y,span(p,.30,.43),k.c),...k.use=='slow'?[oval(x,FLOOR+2,20,k.c,2.5,keys(p,[.30,0],[.36,1],[.84,1],[.90,0]),6)]:dazed(x,p,.32,.86),me(mix(58,26,out),Y,p<.46?TONE.answer:BAD)]},
  range:(o,p)=>{const b=keys(p,[.10,0],[.26,1],[.90,1],[1,0]),x=mix(96,36,b),k=o.them,fill=SELF[k.shape]&&!['shield','mist','daze'].includes(k.shape)?SELF[k.shape]({x:FOE,c:k.c,on:.9,p}):SELF.aura({x:FOE,c:k.c,on:.9,p});return[...fill,foe(),me(x,Y,GOOD),...hits({far:true},p,.44,FOE),...hits({far:true},p,.72,FOE).slice(0,99)]},
  trade:(o,p)=>{const n=o.n,close=!o.far,x=mix(44,close?112:80,keys(p,[.03,0],[.14,1],[.44,1],[.56,0])),fade=1-cl((p-.72)/.18),form=pip[o.form]??pip.mark,out=[foe(),...hits({far:!close},p,.18,FOE).slice(0,close?14:99)];for(let i=0;i<n;i++){const at=.18+.24/n*(i+.5),q=span(p,at-.05,at);if(q!=null)out.push(...SHOT.bolt({x:mix(130,x+R,q),y:Y+5,c:o.them.c,t:q}).slice(-2));out.push(...form(x+(i-(n-1)/2)*15,9,o.them.c,p>at?mix(.14,1,fade):.14),...hurt(x,p,at))}return[...out,me(x,Y,p<.44?GOOD:BAD)]},
  cancel:(o,p)=>{const on=keys(p,[0,1],[.32,1],[.36,0],[.94,0],[1,1]),x=o.far||!near(o.mine)?132:128,k=o.them;return[...SELF[k.shape]?SELF[k.shape]({x,c:k.c,on,p}):SELF.spin({x,c:k.c,on,p}),...on>0?[0,1,2,3].map(i=>{const q=(p*12+i/4)%1;return lens(mix(x-22,70,q),Y-9+i*6,15,4.4,lite(k.c,.25),on*cl((1-q)*5))}):[],foe(x),...use(o,o.mine,p,{a:.18,e:.32,x,pay:.56})]},
  nodash:(o,p)=>{const k=o.them,t=cl((p-.12)/.12),x=keys(p,[.12,AT],[.24,88],[.40,88],[.60,30],[.90,30],[1,AT]),mines=k.shape=='mines';return[...zone(FOE-8,48,12,k.c,1,p),...mines?SPOT.mines({x1:112,c:k.c,t:.5}):[],foe(),...t>0&&t<1?speed(W-x,W-AT,o.mine.c,t).map(flip):[],me(x,Y,p<.5?TONE.wait:BAD),...burst(104,Y,span(p,.24,.38),k.c),...dazed(88,p,.26,.44),...hurt(88,p,.28)]},
 };
 const hold=(x,p)=>[oval(x,8,8,TONE.wait,2.4,.45+.55*wave01(p,6)),line([[x-3,4.5],[x-3,11.5]],2.6,TONE.wait),line([[x+3,4.5],[x+3,11.5]],2.6,TONE.wait)];   // A pause sign: not yet.
 const ab=x=>x&&{...x,c:TINT[x.tint]};
 const dress=a=>{const w=a.t.scene.split(' '),st=w[0]=='stack';return{t:a.t,far:a.far,them:{shape:st?'bolt':w[1],c:TINT[w[2]]},n:st?+w[1]:0,form:w[3],mine:ab(a.tool),mine2:ab(a.tool2)}};
 const f=(a,p)=>F[a.scene](a.dressed??=dress(a),p);f.names=Object.keys(F);return f;
})();
if(typeof module!='undefined')module.exports={answers,options,duel,TONE};
