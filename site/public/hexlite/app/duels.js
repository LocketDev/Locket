// Matchup answers: their ability, what you do about it, and what it gets you.
// answers(me, foe) picks what to show, most useful first.
const TONE={answer:'#7fc4ff',wait:'#f3ca62',in:GOOD,out:BAD};

// ---- Which answer -------------------------------------------------------------------------------------------------
// me.tools: {key,use,shape,tint,cd,fly}. foe.threats: {key,is:[...],act,when,scene,back,extra}.
function answers(me,foe,most=3){
 const found=foe.threats.map((t,i)=>({t,i,all:options(me,foe,t)})),used=new Set,out=[];
 found.sort((a,b)=>b.all[0].score-a.all[0].score||a.i-b.i);
 for(const f of found){
  if(out.some(o=>o.t.key==f.t.key&&after(o.t)==after(f.t)&&(f.all[0].plain||o.scene==f.all[0].scene)))continue;             // One row per ability, unless there's more to say.
  const a=f.all.find(o=>!o.tool||o.plain||!used.has(o.tool.key))??f.all[0];
  if(a.plain&&!f.t.head&&(f.t.extra||f.t.is.includes('nodash')&&out.length))continue;
  if(a.tool&&!a.plain)used.add(a.tool.key);
  out.push({...a,t:f.t,far:me.far,foeFar:foe.far});
 }
 return out.sort((a,b)=>b.score-a.score).slice(0,most);
}
// They've just used it: that's a row of its own beside the danger before it.
const after=t=>!!t.head&&['over','spent','barin'].includes(t.scene.split(' ')[0]);
const spell=s=>s.replace(/(^|\b[Yy]our |\b[Tt]heir |No )P\b/g,'$1passive').replace(/^passive/,'Passive');
function options(me,foe,t){
 const is=w=>t.is.includes(w),cc=is('cc'),K=t.key,it=t.it||'their '+t.key,out=[],only=t.key=='R'&&!t.it;
 const worth=x=>(x.key!='R'||only)&&(cc||only||!t.back||x.cd<=t.back*2.2);                          // No long cooldown for a small poke.
 const own=(...uses)=>uses.flatMap(u=>me.tools.filter(x=>x.use==u)),one=(...u)=>own(...u).find(worth),basic=(...u)=>own(...u).find(x=>x.key!='R');
 const add=(scene,score,tone,head,say,tool,tool2)=>out.push({scene,score:is('key')?Math.max(80,score+(cc?4:0))+4:score+(cc?4:0),tone,head,say:spell(say),tool,tool2});
 const poke=basic('poke'),aim=basic('catch')??basic('grab'),any=aim??own('catch','grab')[0];
 const defend=()=>{let x;
  if(x=one('shield'))add('shield',88,'answer','Shield it',`Your ${x.key} soaks up ${it}`,x);
  if(!is('dash')&&t.fly&&(x=one('wall')))add('wall',87,'answer','Block it',`Your ${x.key} stops ${it}`,x);
  if(x=one('parry'))add('parry',86,'answer','Parry it',cc?`Your ${x.key} stuns them instead`:t.it?`${t.it.replace(/^t/,'T')} does nothing`:`Their ${K} does nothing`,x);
  if(x=one('hop'))add('hop',84,'answer','Dodge it',`Your ${x.key} avoids ${it}`,x);
  if(cc&&(x=one('free')))add('free',80,'answer','Shrug it off',`Your ${x.key} ignores ${it}`,x);
  if(!cc&&!is('dash')&&(x=one('brace')))add('brace',78,'answer','Brace for it',`Your ${x.key} blocks ${it}`,x)};
 const hit=()=>{let x;
  if(t.fly&&(x=one('wall')))add('wall',87,'answer','Block it',`Your ${x.key} stops ${it}`,x);
  if(x=one('parry'))add('parry',86,'answer','Parry it',cc?`Your ${x.key} stuns them instead`:`Your ${x.key} stops ${it}`,x);
  if(x=one('hop'))add('hop',84,'answer','Dodge it',`Your ${x.key} avoids ${it}`,x);
  if(x=one('dodge'))add(foe.far?'brace':'miss',82,'answer','Make it miss',`Your ${x.key} dodges ${it}`,x);
  if(x=one('brace'))add('brace',78,'answer','Brace for it',`Your ${x.key} blocks ${it}`,x)};
 const slowed=()=>{const x=one('push','grab','catch','slow');if(x&&!foe.far)add('holdoff',62,'answer','Hold them off',`Your ${x.key}, then step out`,x)};
 const kite=(say)=>{if(me.far&&!foe.far)add('range',58,'in','Hit from range',say)};
 let x;
 if(is('channel')){x=own('stop','push','grab','catch').sort((a,b)=>(a.key=='R')-(b.key=='R'))[0];if(x)add('cancel',90,'answer','Cancel it',t.it?`Save your ${x.key} for ${it}`:`Your ${x.key} ends their ${K}`,x)}
 if(is('shot')||is('channel')&&!t.extra&&!t.it){
  defend();
  if(!is('aimed')){
   if(x=one('dash'))add('dash',66,'answer','Dash aside',`Save your ${x.key} for ${it}`,x);
   if(aim&&aim.key!='P'&&t.back>=8&&aim.cd<=t.back*2.2)add('after',56,'in',`Sidestep, then ${aim.key}`,(t.it?t.it.replace(/^t/,'T'):`Their ${K}`)+` is gone for ${t.back}s`,aim);
  }}
 if(is('dash')){
  if(cc)defend();
  if(!is('blink')&&!is('unstoppable')&&(x=one('field')))add('field',85,'answer','Stop the dash',`They can't ${K} into your ${x.key}`,x);
  if(!is('blink')&&!is('unstoppable')&&!is('fast')&&(x=one('stop')))add('stop',84,'answer','Stop the dash',`Your ${x.key} as they ${K}`,x);
  if(!is('unstoppable')&&(x=one('push')))add('push',76,'answer','Throw them off',`Your ${x.key} once they land`,x);
  if(x=one('grab','catch'))add('land',70,'answer','Catch the landing',`Your ${x.key} right after their ${K}`,x);
  if(me.far&&(x=one('dash')))add('retreat',64,'answer','Dash out, hit back',`Your ${x.key} after their ${K}`,x);
 }
 if(is('hit'))hit();
 if(is('leave')&&(x=one('dash')))add('out',66,'answer','Dash out in time',`Save your ${x.key} for ${it}`,x);
 if(is('reach')){if(!foe.far&&(x=one('push','grab','catch','slow')))add('holdoff',62,'answer','Hold them off',`Save your ${x.key} for ${it}`,x);kite(`Keep away from ${it}`)}
 if(is('firststun')&&aim)add('pop',80,'wait',`Land your ${aim.key} twice`,'Their P shrugs off the first',aim,aim);
 if(is('away')&&any)add('keep',75,'wait',`Hold your ${any.key}`,`Until their ${K} is used`,any);
 if(is('buff')){
  if(x=one('dodge'))add('miss',82,'answer','Make them miss',`Your ${x.key} dodges the hits`,x);
  if(x=one('parry'))add('miss',80,'answer','Parry the hit',`Your ${x.key} into their ${K}`,x);
  slowed();kite(`While their ${K} is up`)}
 if(is('big')){if(!is('unstoppable'))slowed();kite(t.when.startsWith(K)?`Stay out of reach in their ${K}`:'Stay out of reach until it ends')}
 if(is('around'))kite(`Stay out of their ${K}`);
 if(is('stacks')){kite(t.it?`Keep away from ${it}`:`Don't let them stack ${t.when.replace(/^\d+ /,'')}`);add('trade',54,'out',t.head||'Hit, then step out',t.line||`Leave at ${t.when}`)}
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
 if(is('nodash')){const d=me.tools.find(y=>y.key!='R'&&['dash','catch','grab'].includes(y.use)&&['dash','leap','charge','recoil'].includes(y.shape));if(d)add('nodash',72,'wait','Keep your dash',t.it?`Your ${d.key} fails against ${it}`:`Your ${d.key} fails in their ${K}`,d)}
 out.sort((a,b)=>b.score-a.score);
 return[...out,plain(me,foe,t)];
}
// Nothing of yours helps: what to do about the ability itself.
function plain(me,foe,t){
 const[story,kind]=t.scene.split(' '),K=t.key,both=foe.threats.some(o=>o!=t&&o.key==K&&o.scene.startsWith('over')),make=(score,tone,head,say)=>({plain:true,scene:'marks',score,tone,head,say:spell(say)});
 // Up close the moment after is what you wait for; from range it's the one before.
 if(t.head)return make(!t.is.includes('key')?51:!after(t)?83:me.far||K=='R'?82:84,after(t)?'in':['shield','mist'].includes(kind)?'wait':'out',t.head,t.line);
 if(story=='miss')return make(50,'in','Sidestep, go in',t.back?`Their ${K} is gone for ${t.back}s`:`Their ${K} missed`);
 if(story=='take')return make(48,'in','Take it, hit back',`Their ${K} is gone for ${t.back}s`);
 if(story=='used')return make(49,'in','Hit them now',t.back?`No ${K} for ${t.back}s`:`Their ${K} is used`);
 if(story=='over')return make(47,'wait','Wait, then go in',`Once their ${K} ends`);
 if(story=='barin')return make(46,'in','Go in','They overheat when it is full');
 if(story=='bar')return make(45,'out','Leave before it fills',t.when.startsWith('P')?'Their bar, not their health':`Their ${K} is ready then`);
 if(story=='stack')return make(46,'out','Step out in time',`At ${t.when}`);
 if(both)return make(40,'out','Step out',`While their ${K} is up`);
 if(['shield','mist'].includes(kind))return make(42,'wait','Save your damage',`Their ${K} takes it now`);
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

if(typeof module!='undefined')module.exports={answers,options,TONE};
