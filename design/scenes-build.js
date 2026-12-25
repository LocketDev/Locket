// Puts scenes.txt and the champion cards together into scenes-data.js, and refuses a line that can't be drawn.
const fs=require('fs'),path=require('path'),at=f=>path.join(__dirname,f),S=require('./scenes.js');
const cards=[];for(const l of fs.readFileSync(at('../src/advice/cards.txt'),'utf8').split(/\r?\n/)){if(!l||l[0]=='#')continue;const p=l.split('|').map(x=>x.trim());if(/^\d+ /.test(l)){const[,id,name]=p[0].match(/^(\d+) (.+)$/);cards.push({id:+id,name,cues:[]})}else cards.at(-1).cues.push({key:p[0],when:p[1],act:p[2],why:p[4],icon:p[5],back:+p[6]})}
const say=new Map(fs.readFileSync(at('scenes.txt'),'utf8').split(/\r?\n/).filter(l=>l&&l[0]!='#').map(l=>{const i=l.indexOf(': ');return[l.slice(0,i),l.slice(i+2).split(';').map(x=>x.trim())]}));
const bad=[],known=new Set([S.SHOT,S.REACH,S.SPOT,S.MOVE,S.SELF,S.pip].flatMap(Object.keys).concat('hide','smoke','clone','grow','fly','strike','drain','pool','back','wall','recoil'));
const IN=['miss','take','used','over','barin'];
for(const c of cards){const s=say.get(c.name);if(!s||s.length!=c.cues.length){bad.push(`${c.name}: ${c.cues.length} cues, ${s?s.length:0} drawings`);continue}
 say.delete(c.name);c.cues.forEach((q,i)=>{q.scene=s[i];const[story,kind,tint,form]=s[i].split(' '),here=`${c.name} ${q.when}: ${s[i]}`;
  if(IN.includes(story)!=(q.act=='in'))bad.push(here+' goes the other way than the card');
  if(!/^\d+$/.test(kind)&&!known.has(kind)||!S.TINT[tint]||story=='stack'&&!S.pip[form])bad.push(here+' has an unknown word');
  if(q.when.endsWith('misses')!=(story=='miss'))bad.push(here+' does not say the same as the card');
  try{let last;for(let p=0;p<=1.0001;p+=.01){const m=S.marks(s[i],Math.min(p,1)),t=m.filter(x=>x.k=='tok');
    if(!t.some(x=>x.who=='foe')||!t.some(x=>x.who=='me'))throw'someone is missing';
    for(const x of t)if(x.x<S.R-1||x.x>S.W-S.R+1||x.y<13||x.y>40)throw`${x.who} is off the stage at ${p.toFixed(2)}: ${x.x|0},${x.y|0}`;
    for(const x of m)for(const v of Object.values(x).flat(2))if(typeof v=='number'&&!Number.isFinite(v))throw`not a number at ${p.toFixed(2)}`;
    const w=t.filter(x=>x.a>.5).map(x=>[x.who,x.x,x.y]);if(last)for(const[who,x,y]of w){const o=last.find(l=>l[0]==who);if(o&&w.length==last.length&&Math.hypot(o[1]-x,o[2]-y)>16&&kind!='blink')throw`${who} jumps at ${p.toFixed(2)}`}last=w}
   const e=p=>S.marks(s[i],p).filter(x=>x.k=='tok').map(x=>[x.who,Math.round(x.x),Math.round(x.y),x.a>.5]).join();if(e(0)!=e(1))throw'the loop does not close'}catch(x){bad.push(`${here}: ${x}`)}})}
for(const n of say.keys())bad.push(n+' has no card');
if(bad.length){console.log(bad.join('\n'));process.exitCode=1}
const riot=process.argv[2]&&JSON.parse(fs.readFileSync(process.argv[2])),old=fs.existsSync(at('scenes-data.js'))?new Function('window',fs.readFileSync(at('scenes-data.js'),'utf8')+';return window.SCENES')({}):null;
const img=riot?Object.fromEntries(Object.values(riot.data).map(c=>[c.key,c.image])):null;
for(const c of cards){const m=img?.[c.id];c.img=m?[m.sprite,m.x,m.y]:old?.cards.find(o=>o.id==c.id)?.img}
fs.writeFileSync(at('scenes-data.js'),'window.SCENES='+JSON.stringify({patch:riot?.version||old?.patch,cards}).replace(/\},\{"id"/g,'},\n{"id"')+';\n');
const n=cards.flatMap(c=>c.cues.map(q=>q.scene));console.log(cards.length,'champions,',n.length,'cues,',new Set(n).size,'different drawings from',new Set(n.map(x=>x.split(' ').slice(0,2).join(' '))).size,'movements');
