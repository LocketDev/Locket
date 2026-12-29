// node design/combos-build.js: copies src/advice/combos.txt into combos-data.js for the design page.
const fs=require('fs'),path=require('path'),at=f=>path.join(__dirname,f),src=path.join(__dirname,'../src/advice/combos.txt');
const out={},bad=[];
for(const raw of (fs.existsSync(src)?fs.readFileSync(src,'utf8'):'').split(/\r?\n/)){
 const l=raw.trim();if(!l||l[0]=='#')continue;
 const[id,...cs]=l.split('|').map(x=>x.trim()),m=id.match(/^(\d+) /);
 if(!m){bad.push(l);continue}
 out[m[1]]=cs.filter(Boolean).map(c=>{const[n,st,...why]=c.split(' > ').map(x=>x.trim()),steps=(st||'').replace(/\s+/g,'');if(!n||!/^[QWERAF]+$/.test(steps)||steps.length>7)bad.push(l);return[n,steps,why.join(' > ')]});
}
if(bad.length)console.log(bad.length+' bad combos lines:\n'+bad.join('\n'));
fs.writeFileSync(at('combos-data.js'),'const COMBOS='+JSON.stringify(out)+';\n');
console.log(Object.keys(out).length,'champions,',Object.values(out).flat().length,'combos');
