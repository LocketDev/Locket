// Patch-day tripwire: whether the game data hexlite has saved still matches Riot's Data Dragon.
//   node tools/e2e/patch-check.js           compare, exit 1 on drift
//   node tools/e2e/patch-check.js --update  also print what to change
//   node tools/e2e/patch-check.js <folder>  a hexlite folder of another kind (default: LOCALAPPDATA/hexlite, else tools/e2e/seed/hexlite)
// It only reads; downloads stay in memory. Run it on patch day, when a player could pick a champion hexlite
// doesn't know: GONE is an id hexlite has that Riot dropped, NEW one Riot added that hexlite doesn't know.
// Also validates the hand-maintained ID tables hardcoded in the Rust source (counter.rs, styles.rs, live.rs):
// a patch that removes one of those ids breaks advice silently, and no saved-data check would catch it.
// Exit 75 means it couldn't check (no saved data, no internet), as in drift.js.
const fs=require('fs'),path=require('path'),https=require('https');
const CDN='https://ddragon.leagueoflegends.com',root=path.resolve(__dirname,'../..');
const update=process.argv.includes('--update'),arg=process.argv.slice(2).find(a=>a!='--update');

const get=url=>new Promise((ok,no)=>{const q=https.get(url,{timeout:20000},r=>{let b='';r.setEncoding('utf8');r.on('data',d=>b+=d).on('end',()=>r.statusCode==200?ok(b):no(Error(url+' answered '+r.statusCode)))});q.on('timeout',()=>q.destroy(Error('timeout')));q.on('error',no)});

// The ids and names hexlite has saved: names.json when it's there (what the app loads), else the patch's own
// files, the same way statics.rs reads them. A damaged file is skipped, as statics.rs skips it.
function saved(home){
  const version=fs.readFileSync(home+'/patch.txt','utf8').trim(),dir=home+'/'+version;
  const read=n=>{try{return JSON.parse(fs.readFileSync(dir+'/'+n,'utf8'))}catch{return null}};
  const out={version,champions:new Map(),spells:new Map(),runes:new Map(),items:new Map()};
  const names=read('names.json');
  if(names){const[cs,ss,rs,is]=names;
    for(const[id,name]of cs||[])out.champions.set(id,name);
    for(const[id,name]of ss||[])out.spells.set(id,name);
    for(const[id,name]of rs||[])out.runes.set(id,name);
    for(const k in is||{})out.items.set(+k,is[k])}
  // Items only reach names.json once they've been looked at; the patch's files hold the same ids either way.
  if(!out.champions.size)for(const v of Object.values((read('champion.json')||{}).data||{}))out.champions.set(+v.key,v.name);
  if(!out.spells.size)for(const v of Object.values((read('summoner.json')||{}).data||{}))out.spells.set(+v.key,v.name);
  if(!out.runes.size)for(const s of read('runesReforged.json')||[]){out.runes.set(s.id,s.name);for(const l of s.slots||[])for(const r of l.runes||[])out.runes.set(r.id,r.name)}
  if(!out.items.size)for(const[k,v]of Object.entries((read('item.json')||{}).data||{}))out.items.set(+k,v.name);
  return out;
}

// Riot's ids and names for one patch, from the same four files statics.rs downloads.
async function riot(version){
  const[champion,item,runes,summoner]=await Promise.all(['champion','item','runesReforged','summoner'].map(async n=>JSON.parse(await get(`${CDN}/cdn/${version}/data/en_US/${n}.json`))));
  const out={champions:new Map(),spells:new Map(),runes:new Map(),items:new Map()};
  for(const v of Object.values(champion.data||{}))out.champions.set(+v.key,v.name);
  for(const v of Object.values(summoner.data||{}))out.spells.set(+v.key,v.name);
  for(const s of runes||[]){out.runes.set(s.id,s.name);for(const l of s.slots||[])for(const r of l.runes||[])out.runes.set(r.id,r.name)}
  for(const[k,v]of Object.entries(item.data||{}))out.items.set(+k,v.name);
  return out;
}

// Hand-maintained ID tables hardcoded in the Rust source. A patch that removes one of these ids breaks
// advice silently: the saved-data check above can't see them because they don't come from the saved files.
// Each entry: [file, constant name, category, kind] where kind is:
//   'array'  — const NAME: [i64; N] = [ids...]           (ids may reference other consts)
//   'scalar' — const NAME: i64 = NNNN;
//   'pairs'  — const NAME: [(i64, i64); N] = [(a,b),...]  (both elements are ids)
//   'match'  — ids appearing as `N => M` in a function's match arms (both N and M are ids)
//   'return' — ids returned as bare literals from a function
const RUST_TABLES=[
  ['src/advice/counter.rs','ANTI_HEAL','items','array'],
  ['src/advice/counter.rs','MAGIC','champions','array'],
  ['src/advice/counter.rs','MIXED','champions','array'],
  ['src/advice/counter.rs','PHYSICAL','champions','array'],
  ['src/advice/counter.rs','HEALS','champions','array'],
  ['src/advice/counter.rs','ENCHANTERS','champions','array'],
  ['src/advice/counter.rs','ENGAGE','champions','array'],
  ['src/advice/counter.rs','ATLAS','items','scalar'],
  ['src/advice/counter.rs','swift','items','match'],
  ['src/advice/counter.rs','quest','items','return'],
  ['src/advice/styles.rs','DORANS','items','array'],
  ['src/advice/styles.rs','BOOTS','items','array'],
  ['src/game/live.rs','FORMS','champions','array'],
  ['src/game/live.rs','JAYCE','champions','scalar'],
  ['src/game/live.rs','UDYR','champions','scalar'],
  ['src/game/live.rs','GROWN','items','pairs'],
];

// Extract the ids of one hardcoded table from a Rust source file.
function rustIds(file,name,kind){
  let text;try{text=fs.readFileSync(root+'/'+file,'utf8')}catch{return null}
  // Resolve const references: build a map of `const NAME: i64 = NNNN;` in this file.
  const scalars={};
  for(const m of text.matchAll(/const\s+([A-Z_]+):\s*i64\s*=\s*(\d+)\s*;/g))scalars[m[1]]=+m[2];
  const resolve=token=>{const t=token.trim();if(/^\d+$/.test(t))return +t;return scalars[t]??null};
  if(kind==='scalar')return scalars[name]!=null?[scalars[name]]:null;
  if(kind==='array'){
    const m=text.match(new RegExp('const\\s+'+name+':\\s*\\[i64;[^=]*=\\s*\\[([^\\]]+)\\]'));
    if(!m)return null;
    return m[1].split(',').map(resolve).filter(v=>v!=null);
  }
  if(kind==='pairs'){
    const m=text.match(new RegExp('const\\s+'+name+':\\s*\\[\\(i64,\\s*i64\\)[^=]*=\\s*\\[([^\\]]+)\\]'));
    if(!m)return null;
    const ids=[];
    for(const p of m[1].matchAll(/\((\d+)\s*,\s*(\d+)\)/g)){ids.push(+p[1],+p[2])}
    return ids;
  }
  if(kind==='match'||kind==='return'){
    // Find the function and extract its full body by counting braces (regex [^}]* stops at nested blocks).
    const start=text.search(new RegExp('fn\\s+'+name+'\\b'));
    if(start<0)return null;
    const open=text.indexOf('{',start);
    if(open<0)return null;
    let depth=0,end=open;
    for(let i=open;i<text.length;i++){
      if(text[i]==='{')depth++;
      else if(text[i]==='}'){depth--;if(depth===0){end=i;break}}
    }
    const body=text.slice(open+1,end),ids=[];
    if(kind==='match')for(const m of body.matchAll(/(\d+)\s*=>\s*(\d+)/g)){ids.push(+m[1],+m[2])}
    else for(const m of body.matchAll(/\{\s*(\d+)\s*\}/g))ids.push(+m[1]);
    return ids;
  }
  return null;
}

const CATS=[['champions','champion'],['items','item'],['runes','rune'],['spells','spell']];

(async()=>{
  const local=process.env.LOCALAPPDATA&&process.env.LOCALAPPDATA+'/hexlite';
  const home=arg?path.resolve(arg):(local&&fs.existsSync(local+'/patch.txt')?local:root+'/tools/e2e/seed/hexlite');
  if(!fs.existsSync(home+'/patch.txt')){console.log('no saved game data in '+home+': run hexlite once first');process.exit(75)}
  const ours=saved(home);
  if(!ours.champions.size&&!ours.runes.size){console.log('no saved game data in '+home+': run hexlite once first');process.exit(75)}
  const latest=JSON.parse(await get(CDN+'/api/versions.json')).find(v=>/^\d/.test(v));
  const theirs=await riot(latest);
  console.log(`saved: patch ${ours.version} (${home})`);
  console.log(`Riot's latest: ${latest}`+(ours.version==latest?'':' — the saved data is behind'));
  let bad=0;const plan=[];
  for(const[cat,one]of CATS){
    const gone=[...ours[cat].keys()].filter(id=>!theirs[cat].has(id)),fresh=[...theirs[cat].keys()].filter(id=>!ours[cat].has(id));
    for(const id of gone){console.log(`GONE ${one} ${id} "${ours[cat].get(id)}": hexlite has it, Riot doesn't`);bad++;plan.push(`- ${one} ${id} "${ours[cat].get(id)}"`)}
    for(const id of fresh){console.log(`NEW ${one} ${id} "${theirs[cat].get(id)}": Riot has it, hexlite doesn't`);bad++;plan.push(`+ ${one} ${id} "${theirs[cat].get(id)}"`)}
  }
  // Hardcoded ID tables in the Rust source: these don't come from the saved files, so the check above
  // can't see them. A patch that removes one breaks advice silently.
  for(const[file,name,cat,kind]of RUST_TABLES){
    const ids=rustIds(file,name,kind);
    if(!ids){console.log(`WARN ${file}:${name}: couldn't parse, skipped`);continue}
    for(const id of ids){
      if(!theirs[cat].has(id)){
        const label=theirs[cat].get(id)||ours[cat].get(id)||'?';
        console.log(`GONE ${cat==='champions'?'champion':'item'} ${id} in ${file}:${name}: hardcoded, Riot doesn't have it`);
        bad++;plan.push(`- ${file}:${name} id ${id}`);
      }
    }
  }
  if(update&&bad){
    console.log('\n--update: what to change to match '+latest+':');
    for(const p of plan)console.log('  '+p);
    console.log('statics.rs reads these ids from the saved files, not from its own code: run hexlite once on '+latest+', or copy the new patch folder into tools/e2e/seed.');
    console.log('Hardcoded tables (counter.rs, styles.rs, live.rs) need a hand edit: remove the gone ids or update them to their replacements.');
  }
  console.log(bad?bad+' DIFFERENT':'ALL THE SAME');
  process.exit(bad?1:0);
})().catch(e=>{console.error(e.message);process.exit(75)});
