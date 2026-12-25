// Puts kits.txt, threats.txt, scenes-data.js and Riot's ability data together into duels-data.js, and checks every pair.
// node design/duels-build.js [championFull.json] [meraki champions.json]: without the two files, the saved ability facts are used.
const fs=require('fs'),path=require('path'),at=f=>path.join(__dirname,f),load=(f,n)=>new Function('window',fs.readFileSync(at(f),'utf8')+';return window.'+n)({});
const S=load('scenes-data.js','SCENES'),bad=[],rows=f=>new Map(fs.readFileSync(at(f),'utf8').split(/\r?\n/).filter(l=>l&&l[0]!='#').map(l=>{const i=l.indexOf(': ');return[l.slice(0,i),l.slice(i+2)]}));
const kits=rows('kits.txt'),threats=rows('threats.txt'),[riot,mer]=process.argv.slice(2,4).map(f=>JSON.parse(fs.readFileSync(f)));
let facts=riot?{}:load('duels-data.js','DUELS').facts;
const clean=t=>t.replace(/<[^>]+>/g,'').replace(/\s+/g,' ');
// Meraki says "special" for these, so they are set by hand: true when a wall destroys it.
const FLY={'Ashe E':1,'Fizz R':1,'Illaoi E':1,'Lux W':1,'Pyke Q':1,'Aphelios R':1,'Zeri W':1,'Lillia E':1,'Xayah Q':1,'Yasuo Q':1,'Draven Q':0,'Graves Q':1,'Pantheon Q':0,"K'Sante Q":0,'Samira Q':1,'Mel W':0,'Olaf Q':1,'Syndra E':0,"Vel'Koz E":0,'Orianna Q':0,'Azir Q':0,'Qiyana R':0,'Nunu & Willump W':0};
if(riot){const D=Object.values(riot.data);for(const c of S.cards){const r=D.find(x=>+x.key==c.id),m=mer?.[r.id];facts[c.name]={far:r.stats.attackrange>=300,ab:Object.fromEntries([r.passive,...r.spells].map((s,i)=>{const k='PQWER'[i],f=(m?.abilities[k]||[]).map(a=>a.projectile);return[k,{icon:s.image.full,cd:Math.round(s.cooldown?.[0]||0),fly:FLY[c.name+' '+k]!=null?!!FLY[c.name+' '+k]:f.includes('TRUE')}]}))};facts[c.name].words=Object.fromEntries([r.passive,...r.spells].map((s,i)=>['PQWER'[i],clean((s.tooltip||'')+' '+s.description)]))}}

const src=fs.readFileSync(at('scenes.js'),'utf8').replace(/if\(typeof module.*/,'')+fs.readFileSync(at('duels.js'),'utf8').replace(/if\(typeof module.*/,'')+';return{answers,options,duel,SHOT,REACH,SPOT,MOVE,SELF,TINT}',E=new Function(src)();
const CC=/stun|root|snar|charm|fear|flee|taunt|sleep|drows|knock|airborne|toss|fling|pull|drag|suppress|polymorph|silenc|ground/i,MUST={catch:CC,grab:CC,push:/knock|fling|toss|launch|pull|push/i,stop:CC,field:/ground|stops enemy dash|interrupt|dash/i,dash:/dash|leap|jump|blink|teleport|hop|vault|flies|flips|knock|lunge|launches herself|spins through|rolls a/i,hop:/untargetable/i,wall:/projectile|missile/i,shield:/blocks the next|crowd control immunity/i,parry:/parr/i,free:/immun|cleans|remov|unstoppable|resists|prevents/i,dodge:/dodg|blind|blocked/i,slow:/slow/i,break:/shield/i,brace:/immune/i,poke:/damage|shoots/i};
const USES=Object.keys(MUST),shapes=new Set(['hit','gone','pole','pool','recoil',...['SHOT','REACH','SPOT','MOVE','SELF'].flatMap(k=>Object.keys(E[k]))]),IS=new Set('shot dash away buff around big stacks wall spellshield noattacks parry gone back nodash channel own cc fast blink aimed unstoppable'.split(' '));
const champs=S.cards.map(c=>{const f=facts[c.name],k=kits.get(c.name),t=threats.get(c.name);if(!k||!t){bad.push(c.name+' is missing from kits.txt or threats.txt');return}
 const[dmg,...list]=k.split(';').map(x=>x.trim()),tools=list.map(l=>{const w=l.split(' '),[key,use]=w,tint=w.at(-1),shape=w.length>3?w[2]:use=='shield'?'shield':'ready',a=f.ab[key];
   if(!USES.includes(use)||!E.TINT[tint]||!shapes.has(shape))bad.push(`${c.name}: "${l}" has an unknown word`);
   if(f.words&&!MUST[use]?.test(f.words[key]))bad.push(`${c.name} ${key} as ${use}: Riot's text doesn't say so: ${f.words[key].slice(0,140)}`);
   return{key,use,shape,tint,cd:a.cd,fly:a.fly,icon:a.icon}});
 if(!['hits','casts'].includes(dmg))bad.push(c.name+': hits or casts?');
 const[main,...extra]=t.split('|').map(x=>x.trim()),cues=main.split(';').map(x=>x.trim());if(cues.length!=c.cues.length){bad.push(`${c.name}: ${c.cues.length} cues, ${cues.length} threats`);return}
 const read=(w,key)=>{const is=w.replace(/[+-]fly/,'').split('+');for(const x of is)if(!IS.has(x))bad.push(`${c.name}: unknown threat "${x}"`);if(is.includes('cc')&&f.words&&!CC.test(f.words[key]))bad.push(`${c.name} ${key}: Riot's text has no stun`);return{is,fly:w.includes('+fly')||!w.includes('-fly')&&f.ab[key].fly}};
 const th=c.cues.map((q,i)=>({key:q.key,when:q.when.replace(new RegExp('^'+q.key+' (?=\\d|Bar|Half)'),''),act:q.act,back:q.back,icon:q.icon,scene:q.scene,...read(cues[i],q.key)}));
 const EX={channel:'up spin',wall:'up shield'};for(const e of extra){const[key,w]=e.split(' ');th.push({key,when:key+' is up',act:'out',back:f.ab[key].cd,icon:f.ab[key].icon,scene:EX[w]+' '+(w=='wall'?'frost':'blood'),extra:1,...read(w,key)})}
 return{id:c.id,name:c.name,img:c.img,far:f.far,casts:dmg=='casts',tools,threats:th}}).filter(Boolean);
// Every pair: something to show, short enough, and drawn inside the stage without a jump.
const used={},drawn=new Map,heads=new Map;let own=0,n=0,none=[];
for(const me of champs){let mine=0;for(const foe of champs){if(me==foe)continue;n++;const a=E.answers(me,foe);if(!a.length)bad.push(`${me.name} into ${foe.name}: nothing`);
 if(a.some(x=>!x.plain)){own++;mine++}for(const x of a){used[x.scene]=(used[x.scene]||0)+1;heads.set(x.head,(heads.get(x.head)||0)+1);if(x.head.length>23||x.say.length>40)bad.push(`too long: ${x.head} / ${x.say}`);const k=[x.scene,x.t.scene,x.t.is,x.tool?.shape,x.tool?.use,x.tool2?.shape,x.far].join();if(!drawn.has(k))drawn.set(k,[x,me.name+' into '+foe.name])}}
 if(mine<40)none.push(me.name+' '+mine)}
for(const[a,who]of drawn.values()){let last;try{for(let i=0;i<=100;i++){const p=i/100,m=E.duel(a,p),t=m.filter(x=>x.k=='tok');for(const x of m)for(const v of Object.values(x).flat(2))if(typeof v=='number'&&!Number.isFinite(v))throw`not a number at ${p}`;
  for(const w of['me','foe'])if(!t.some(x=>x.who==w))throw w+' is missing at '+p;for(const x of t)if(x.x<17||x.x>177||x.y<13||x.y>40)throw`${x.who} is off the stage at ${p}: ${x.x|0},${x.y|0}`;
  const see=t.filter(x=>x.a>.5&&x.s>.7);if(last)for(const x of see){const o=last.find(l=>l.who==x.who);if(o&&see.length==last.length&&Math.hypot(o.x-x.x,o.y-x.y)>17)throw`${x.who} jumps at ${p}`}last=see}
  const e=p=>E.duel(a,p).filter(x=>x.k=='tok'&&x.a>.5).map(x=>[x.who,Math.round(x.x),Math.round(x.y)]).join();if(e(0)!=e(1))throw'the loop does not close: '+e(0)+' / '+e(1)}catch(x){bad.push(`${a.scene} (${a.t.scene}${a.tool?', '+a.tool.key+' '+a.tool.shape:''}) ${who}: ${x.stack||x}`)}}
const slim=Object.fromEntries(Object.entries(facts).map(([k,{words,...v}])=>[k,v]));
fs.writeFileSync(at('duels-data.js'),'window.DUELS='+JSON.stringify({patch:S.patch,champs,facts:slim}).replace(/\},\{"id"/g,'},\n{"id"')+';\n');
// The same for the app: src/advice/duels.rs reads it.
fs.writeFileSync(at('../src/advice/duels.txt'),['# Written by design/duels-build.js from kits.txt and threats.txt. Change those, not this.','# id name|reach, damage|ability use shape cooldown flies;...|ability back flies extra story what kinds when;...',
 ...champs.map(c=>[c.id+' '+c.name,(c.far?'far':'near')+' '+(c.casts?'casts':'hits'),c.tools.map(t=>[t.key,t.use,t.shape,t.cd,+!!t.fly].join(' ')).join(';'),c.threats.map(t=>[t.key,t.back,+!!t.fly,t.extra||0,...t.scene.split(' ').slice(0,2),t.is.join('+'),t.when].join(' ')).join(';')].join('|'))].join('\n')+'\n');
if(process.env.PAIRS)fs.writeFileSync(process.env.PAIRS,champs.flatMap(a=>champs.filter(x=>x!=a).map(x=>[a.id,x.id,...E.answers(a,x).map(r=>[r.t.key,r.tone,r.head,r.say,r.tool?.key||'-',r.tool2?.key||'-'].join('/'))].join('|'))).sort().join('\n'));
if(bad.length){console.log([...new Set(bad)].slice(0,70).join('\n'),'\n',bad.length,'problems');process.exitCode=1}
console.log(champs.length,'champions,',n,'pairs,',own,'with an answer that depends on you,',drawn.size,'different drawings');console.log(Object.entries(used).sort((a,b)=>b[1]-a[1]).map(x=>x.join(' ')).join(', '));console.log('few answers:',none.join(', ')||'none');
