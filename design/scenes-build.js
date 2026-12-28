// Puts scenes.txt and the champion cards together into scenes-data.js, and refuses a line with unknown words.
const fs=require('fs'),path=require('path'),at=f=>path.join(__dirname,f),S=require('./scenes.js');
const cards=[];for(const l of fs.readFileSync(at('../src/advice/cards.txt'),'utf8').split(/\r?\n/)){if(!l||l[0]=='#')continue;const p=l.split('|').map(x=>x.trim());if(/^\d+ /.test(l)){const[,id,name]=p[0].match(/^(\d+) (.+)$/);cards.push({id:+id,name,cues:[]})}else cards.at(-1).cues.push({key:p[0],when:p[1],act:p[2],why:p[4],icon:p[5],back:+p[6]})}
const say=new Map(fs.readFileSync(at('scenes.txt'),'utf8').split(/\r?\n/).filter(l=>l&&l[0]!='#').map(l=>{const i=l.indexOf(': ');return[l.slice(0,i),l.slice(i+2).split(';').map(x=>x.trim())]}));
const bad=[],WORDS=new Set('orb heart bolt spear arrow blade roll wave tornado volley pair hook lash scythe beam cone boomerang circle spikes cage lob bounce star rain wall mines keg dash charge leap blink roll swing shield thorns spin aura ready mist daze drop flame snow spark mark bomb hide smoke clone grow fly strike drain pool back recoil'.split(' ')),PIPS=new Set(['drop','flame','snow','spark','mark','bomb']);
const IN=['miss','take','used','over','barin','spent'];
for(const c of cards){const s=say.get(c.name);if(!s||s.length!=c.cues.length){bad.push(`${c.name}: ${c.cues.length} cues, ${s?s.length:0} drawings`);continue}
 say.delete(c.name);c.cues.forEach((q,i)=>{q.scene=s[i];const[story,kind,tint,form]=s[i].split(' '),here=`${c.name} ${q.when}: ${s[i]}`;
  if(IN.includes(story)!=(q.act=='in'))bad.push(here+' goes the other way than the card');
  if(!/^\d+$/.test(kind)&&!WORDS.has(kind)||!S.TINT[tint]||story=='stack'&&!PIPS.has(form))bad.push(here+' has an unknown word');
  if(q.when.endsWith('misses')!=(story=='miss'))bad.push(here+' does not say the same as the card');})}
for(const n of say.keys())bad.push(n+' has no card');
if(bad.length){console.log(bad.join('\n'));process.exitCode=1}
const riot=process.argv[2]&&JSON.parse(fs.readFileSync(process.argv[2])),old=fs.existsSync(at('scenes-data.js'))?new Function('window',fs.readFileSync(at('scenes-data.js'),'utf8')+';return window.SCENES')({}):null;
const img=riot?Object.fromEntries(Object.values(riot.data).map(c=>[c.key,c.image])):null;
for(const c of cards){const m=img?.[c.id];c.img=m?[m.sprite,m.x,m.y]:old?.cards.find(o=>o.id==c.id)?.img}
fs.writeFileSync(at('scenes-data.js'),'window.SCENES='+JSON.stringify({patch:riot?.version||old?.patch,cards}).replace(/\},\{"id"/g,'},\n{"id"')+';\n');
const n=cards.flatMap(c=>c.cues.map(q=>q.scene));console.log(cards.length,'champions,',n.length,'cues,',new Set(n).size,'different drawings from',new Set(n.map(x=>x.split(' ').slice(0,2).join(' '))).size,'movements');
