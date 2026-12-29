// Whether the real League still answers the way fake.js does: after a patch, with the client open.
//   node tools/e2e/drift.js         what can be asked right now
//   node tools/e2e/drift.js watch   until the client closes, so also the lobby, champ select, the game and its result
// It only reads. It says which fields are gone, by the names fake.js has for them: never a value, so no player's name.
const fs=require('fs'),path=require('path'),https=require('https'),{spawn}=require('child_process');
const root=path.resolve(__dirname,'../..'),home=root+'/target/x/drift',watch=process.argv[2]=='watch',sleep=ms=>new Promise(r=>setTimeout(r,ms));
// Fields League leaves out until there's something to say.
const OPTIONAL=['game-settings.HUD.MinimapEnableAllTimers'];

function leagueDir(){
  if(process.env.LOCKET_LEAGUE_DIR)return process.env.LOCKET_LEAGUE_DIR;
  try{const t=fs.readFileSync(process.env.ProgramData+'/Riot Games/Metadata/league_of_legends.live/league_of_legends.live.product_settings.yaml','utf8');return /product_install_full_path:\s*"?([^"\r\n]+)/.exec(t)[1].trim()}catch{return 'C:/Riot Games/League of Legends'}
}
const client=dir=>{try{const [,,port,pass]=fs.readFileSync(dir+'/lockfile','utf8').trim().split(':');return{port:+port,auth:'Basic '+Buffer.from('riot:'+pass).toString('base64')}}catch{return null}};
// Gives {code,v}; code 0 is nobody there.
const ask=(c,p,method='GET',body)=>new Promise(ok=>{const q=https.request({host:'127.0.0.1',port:c.port,path:p,method,rejectUnauthorized:false,agent:false,timeout:8000,headers:{authorization:c.auth,'content-type':'application/json'}},r=>{
  let b='';r.setEncoding('utf8');r.on('data',d=>b+=d).on('end',()=>{let v=null;try{v=JSON.parse(b)}catch{}ok({code:r.statusCode,v})}).on('error',()=>ok({code:0}))});q.on('timeout',()=>q.destroy()).on('error',()=>ok({code:0}));q.end(body&&JSON.stringify(body))});

const kind=v=>v===null||v===undefined?'nothing':Array.isArray(v)?'list':typeof v;
// Runes in a lobby are text inside the text.
const open=v=>{if(typeof v=='string'&&v[0]=='{')try{return JSON.parse(v)}catch{}return v};
// `ours` and `theirs` are every value seen in one place, so a field only has to be in one entry of a list.
function compare(ours,theirs,at,bad){
  ours=ours.map(open).filter(v=>kind(v)!='nothing');theirs=theirs.map(open).filter(v=>kind(v)!='nothing');
  if(!ours.length||!theirs.length)return;
  const want=kind(ours[0]),got=theirs.filter(v=>kind(v)==want);
  if(!got.length){bad.push(`${at}: ${want} in fake.js, ${kind(theirs[0])} in League`);return}
  if(want=='list'){
    const a=ours.flat(),b=got.flat();
    // Each kind of event has its own fields.
    if(a.some(e=>e&&e.EventName)){for(const n of new Set(a.map(e=>e.EventName)))compare(a.filter(e=>e.EventName==n),b.filter(e=>e&&e.EventName==n),`${at}[${n}]`,bad);return}
    compare(a,b,at+'[]',bad);
  }else if(want=='object')for(const k of new Set(ours.flatMap(Object.keys))){
    const p=at+'.'+k;
    if(got.some(o=>k in o))compare(ours.map(o=>o[k]),got.map(o=>o[k]),p,bad);
    else if(!OPTIONAL.some(o=>p.endsWith(o)))bad.push(`${p}: not in League any more`);
  }
}

// What can be asked in each phase, and what the fake has to go through to be there too.
const ALWAYS=['/lol-gameflow/v1/gameflow-phase','/lol-summoner/v1/current-summoner','/lol-perks/v1/pages','/lol-perks/v1/inventory','/lol-item-sets/v1/item-sets/ID/sets','/lol-champion-mastery/v1/local-player/champion-mastery','/lol-ranked/v1/current-ranked-stats','/lol-ranked/v1/ranked-stats/PUUID','/lol-match-history/v1/products/lol/PUUID/matches?begIndex=0&endIndex=19','/lol-game-settings/v1/game-settings'];
const PHASES={
  Lobby:{ask:['/lol-lobby/v2/lobby'],steps:['lobby']},
  Swiftplay:{ask:['/lol-lobby/v2/lobby','/lol-lobby/v1/lobby/members/localMember/player-slots'],steps:['swift']},
  ChampSelect:{ask:['/lol-champ-select/v1/session','/lol-champ-select/v1/pickable-champion-ids'],steps:['select','hover?c=266','foe?c=122']},
  InProgress:{ask:['/lol-gameflow/v1/session','/liveclientdata/allgamedata','/liveclientdata/activeplayer'],steps:['ten','start','game']},
  EndOfGame:{ask:['/lol-end-of-game/v1/eog-stats-block'],steps:['select','hover?c=266','foe?c=122','over']}};

(async()=>{
  const dir=leagueDir();let real=client(dir);
  if(!real||!(await ask(real,ALWAYS[0])).code){console.log("League's client isn't open, so there is nothing to compare with");process.exit(75)}
  for(const f of ['key.pem','cert.pem'])if(!fs.existsSync(__dirname+'/'+f)){console.log('no certificate yet: run ./x.cmd e2e once');process.exit(75)}
  // In a folder of its own, so it can run beside e2e.
  fs.rmSync(home,{recursive:true,force:true,maxRetries:5});fs.mkdirSync(home+'/League',{recursive:true});for(const f of ['key.pem','cert.pem'])fs.copyFileSync(__dirname+'/'+f,home+'/'+f);
  const child=spawn(process.execPath,[__dirname+'/fake.js'],{cwd:home,stdio:['ignore','pipe','inherit']});process.on('exit',()=>child.kill());for(const s of ['SIGINT','SIGTERM'])process.on(s,()=>process.exit(1));
  await new Promise((ok,no)=>{child.stdout.once('data',ok);child.once('exit',()=>no(Error("fake.js didn't start")))});
  const fake=client(home+'/League'),game=process.env.LOCKET_GAME_URL?+new URL(process.env.LOCKET_GAME_URL).port:2999;
  await ask(fake,'/lol-perks/v1/pages','POST',{name:'Locket',primaryStyleId:8000,subStyleId:8400,selectedPerkIds:[8010],current:true});
  // The last look at an answer counts: some only fill up after a moment.
  const found=new Map();
  async function look(paths){
    const who=c=>ask(c,'/lol-summoner/v1/current-summoner').then(r=>r.v||{}),[a,b]=[await who(fake),await who(real)];
    for(const p of paths){
      const live=p.startsWith('/live'),fill=me=>p.replace('PUUID',me.puuid).replace('ID',me.summonerId),name=p.split('?')[0].replace(/^\/(lol-)?/,'');
      const ours=await ask(fake,fill(a)),theirs=await ask(live?{...real,port:game,auth:''}:real,fill(b)),bad=[];
      if(ours.code!=200)throw Error('fake.js has no '+p);
      // No game data is a game that's still loading. Closing the client is no change either.
      if(!theirs.code||live&&theirs.code!=200)continue;
      if(theirs.code!=200)bad.push(`${name}: League answers ${theirs.code}`);else compare([ours.v],[theirs.v],name,bad);
      found.set(name,bad);
    }
  }
  await look(ALWAYS);
  const seen=new Set();let was='',next=0;
  while(true){
    real=client(dir)||real;const r=await ask(real,ALWAYS[0]);if(!r.code)break;
    let phase=r.v;if(phase=='Lobby'){const l=(await ask(real,'/lol-lobby/v2/lobby')).v;if(l&&l.gameConfig&&l.gameConfig.gameMode=='SWIFTPLAY')phase='Swiftplay'}
    const now=PHASES[phase];
    if(now&&(phase!=was||Date.now()>next)){
      if(phase!=was)for(const s of now.steps)await ask(fake,'/_do/'+s);
      await look(now.ask);
      // Gone on in between: what was asked last says nothing.
      const after=(await ask(real,ALWAYS[0])).v;if(after!=r.v)for(const p of now.ask)found.delete(p.replace(/^\/(lol-)?/,''));else seen.add(phase);
      next=Date.now()+30000;
    }
    was=phase;if(!watch)break;await sleep(3000);
  }
  const bad=[...found.values()].flat();for(const b of bad)console.log('CHANGED',b);
  console.log(`${found.size} answers compared (${[...found.keys()].join(', ')})`);
  const missed=Object.keys(PHASES).filter(p=>!seen.has(p));if(missed.length)console.log('not seen:',missed.join(', '));
  console.log(bad.length?bad.length+' CHANGED: check what src/ reads, then make fake.js the same':'ALL THE SAME');process.exit(bad.length?1:0);
})().catch(e=>{console.error(e);process.exit(1)});
