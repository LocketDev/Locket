// End to end: drives fake.js and the real exe, checks what the client received.
// Run it with `./x.cmd e2e`. It stops every hexlite.exe when it ends, so x.cmd refuses while one is open.
const exe=require('path').resolve(process.argv[2]);process.chdir(__dirname);
const {spawn,execSync}=require('child_process'),https=require('https'),fs=require('fs');
const env={...process.env,HEXLITE_LEAGUE_DIR:process.cwd()+'/League',LOCALAPPDATA:process.cwd()+'/data'};
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
fs.rmSync('data',{recursive:true,force:true});fs.mkdirSync('data/hexlite',{recursive:true});fs.mkdirSync('League',{recursive:true});
// Saved names and icons, so the test needs no downloads. Not in git; without it the app fetches them.
if(fs.existsSync('seed'))fs.cpSync('seed','data',{recursive:true});
// A throwaway certificate for 127.0.0.1, made on first use.
if(!fs.existsSync('key.pem'))execSync('openssl req -x509 -newkey rsa:2048 -nodes -days 3650 -subj "/CN=127.0.0.1" -keyout key.pem -out cert.pem',{stdio:'ignore',env:{...process.env,MSYS_NO_PATHCONV:'1',PATH:process.env.PATH+';C:\\Program Files\\Git\\usr\\bin;C:\\Program Files\\Git\\mingw64\\bin'}});
fs.rmSync('League/lockfile',{force:true});
const fake=spawn('node',['fake.js'],{stdio:'inherit'});
const step=s=>new Promise((ok,no)=>https.get({host:'127.0.0.1',port:+fs.readFileSync('port.txt'),path:'/_do/'+s,rejectUnauthorized:false,agent:false},r=>{let b='';r.on('data',d=>b+=d).on('end',()=>ok(JSON.parse(b)))}).on('error',no));
const ps=()=>{try{return JSON.parse('['+execSync(`powershell -NoProfile -Command "Get-CimInstance Win32_Process -Filter \\"name='hexlite.exe'\\" | % { $p=Get-Process -Id $_.ProcessId; @{id=$_.ProcessId;mode=($_.CommandLine -split ' ')[-1];cpu=$p.CPU;mb=[math]::Round($p.PrivateMemorySize64/1MB,1);ws=[math]::Round($p.WorkingSet64/1MB,1);threads=$p.Threads.Count} | ConvertTo-Json -Compress }"`).toString().trim().split(/\r?\n/).filter(Boolean).join(',')+']')}catch(e){return []}};
let bad=0;const check=(n,ok,x)=>{console.log(ok?'PASS':'FAIL',n,ok?'':JSON.stringify(x));if(!ok)bad++};
const until=async(f,ms=15000)=>{const t=Date.now();let s;while(Date.now()-t<ms){s=await step('state');if(f(s))return s;await sleep(200)}return s};
const spent=[],mark=n=>{const w=ps().find(x=>x.mode=='--window');if(w)spent.push([n,w.cpu])};
const mine=s=>s.pages.filter(p=>p.name.startsWith('Hexlite'));
(async()=>{
  await sleep(800);env.HEXLITE_GAME_URL='https://127.0.0.1:'+fs.readFileSync('port.txt','utf8').trim();
  fs.writeFileSync('data/hexlite/settings.json','{"show":true}');spawn(exe,['--tray'],{env,detached:true,stdio:'ignore'}).unref();
  let s=await until(s=>s.clients==1);check('tray watcher connects',s.clients==1,s);
  let p=ps();check('one process, tray mode',p.length==1&&p[0].mode=='--tray',p);
  {const has=()=>{try{return fs.readdirSync('data/hexlite/builds').some(f=>f.startsWith('ranked-86-'))}catch{return false}};for(let i=0;i<75&&!has();i++)await sleep(200);check('idle: the mastery champion is ready before any pick',has())}
  await step('select');await sleep(3500);p=ps();check('champ select opens the window, watcher gone',p.length==1&&p[0].mode=='--window',p);mark('open');
  await until(s=>s.clients==1);await step('hover?c=266');await sleep(2500);s=await step('state');check('hovering imports nothing',mine(s).length==0,s.pages);mark('hover');
  await step('lock');s=await until(s=>mine(s).length&&s.sets.itemSets.length==2&&s.spells[1]==4);
  check('runes: 9 perks, current',mine(s).length==1&&mine(s)[0].selectedPerkIds.length==9&&mine(s)[0].current,s.pages);
  check('own page and set kept',s.pages.some(p=>p.id==1)&&s.sets.itemSets.some(x=>x.title=='My own set'),s);
  check('item set for champion',s.sets.itemSets.some(x=>x.title=='Hexlite: Aatrox Top'&&x.associatedChampions[0]==266&&x.blocks.length>=4),s.sets);
  check('flash stays on D',s.spells[0]==4,s.spells);
  mark('import');
  await step('foe?c=122');s=await until(s=>s.sets.itemSets.some(x=>x.blocks&&x.blocks.some(b=>/into Darius$/.test(b.type))),12000);
  check('the enemy laner adds items for them, runes untouched',s.sets.itemSets.some(x=>x.title=='Hexlite: Aatrox Top'&&x.blocks.some(b=>/into Darius$/.test(b.type)&&b.items.length))&&s.log.filter(x=>x=='POST /lol-perks/v1/pages').length==1,{sets:s.sets,log:s.log});
  mark('enemy');
  await step('clear');await step('spam');await sleep(800);s=await step('state');check('repeated events do nothing',s.log.length==0,s.log);
  mark('repeated events');console.log('window cpu s by step:',spent.map(([n,c],i)=>n+' '+(c-(i?spent[i-1][1]:0)).toFixed(2)).join(', '));
  {const a=ps()[0];await sleep(13000);const b=ps()[0];await sleep(5000);const c=ps()[0];console.log('window',c,'startup+import cpu s:',a.cpu,'lane scenes cpu s:',(b.cpu-a.cpu).toFixed(3),'idle cpu s over 5 s:',(c.cpu-b.cpu).toFixed(3));check('the window rests once the lane scenes have played',c.cpu-b.cpu<0.05,c.cpu-b.cpu)}
  await step('game');await sleep(3500);p=ps();check('game start: back to tray only',p.length==1&&p[0].mode=='--tray',p);
  {let l=[];try{l=JSON.parse(fs.readFileSync('data/hexlite/picks.json'))}catch{}check('the game is remembered',l.length==1&&l[0][0]==266&&l[0][1]=='top',l)}
  {let p={};try{p=JSON.parse(fs.readFileSync('data/hexlite/plan.json'))}catch{}check('the plan for the panel is saved',p.champion==266&&p.enemy==122&&p.items&&p.items.length>=3&&p.max.length==3,p)}
  await until(s=>s.clients==1);const a=ps()[0];await sleep(15000);const b=ps()[0];console.log('in game (tray)',b,'cpu seconds used over 15 s:',(b.cpu-a.cpu).toFixed(3));
  spawn(exe,[],{env,detached:true,stdio:'ignore'}).unref();await sleep(5000);p=ps();check('opened during a game, the window stays',p.length==1&&p[0].mode=='--window',p);
  await step('over');{const has=()=>{try{return JSON.parse(fs.readFileSync('data/hexlite/history.json'))}catch{return[]}};for(let i=0;i<40&&!has().length;i++)await sleep(200);const h=has(),t=JSON.stringify(h);
   check('the result is kept: champion, lane, enemy, won, early killer; no names',h.length==1&&h[0].champion==266&&h[0].lane=='top'&&h[0].enemy==122&&h[0].won===true&&String(h[0].early)=='122'&&!/Someone|Me/.test(t),h)}
  await step('lobby');await step('select?mode=ARAM&pos=');await sleep(3500);await until(s=>s.clients==1);await step('hover?c=22');
  s=await until(s=>mine(s).some(p=>p.name=='Hexlite: Ashe ARAM'));check('ARAM imports without a lock; old page replaced',mine(s).length==1&&mine(s)[0].name=='Hexlite: Ashe ARAM',s.pages);
  await step('lobby');await step('full');await step('select');await sleep(800);await step('hover?c=145');await step('lock');
  {const t=Date.now();s=await until(s=>s.sets.itemSets.some(x=>x.title.includes("Kai'Sa")),8000);console.log('new champion, not saved: imported after',Date.now()-t,'ms');await sleep(500);s=await step('state')}
  check('full rune pages: own page untouched, items still set',s.pages.length==1&&s.pages[0].id==1&&s.sets.itemSets.some(x=>x.title.includes("Kai'Sa")),s);
  for(const x of ps())try{process.kill(x.id)}catch{}
  fs.writeFileSync('data/hexlite/settings.json','{"runes":true,"items":true,"spells":false,"popup":false}');await step('lobby');spawn(exe,['--tray'],{env,detached:true,stdio:'ignore'}).unref();
  await sleep(1500);s=await step('state');s.pages.length;await step('room');await step('select');await step('hover?c=22');await step('lock');s=await until(s=>mine(s).length);p=ps();
  check('popup off: tray imports by itself, no window',mine(s).length==1&&p.length==1&&p[0].mode=='--tray',{p,pages:s.pages});
  // A: room for another page: post the new one first, then delete older hexlite pages.
  await until(s=>s.sets.itemSets.some(x=>x.title=='Hexlite: Ashe Top'),3000);
  const oldA=mine(await step('state'))[0].id;await step('clear');
  await step('lobby');await step('select');await step('hover?c=145');await step('lock');
  s=await until(s=>mine(s).length==1&&mine(s)[0].name.includes("Kai'Sa")&&s.log.some(x=>x.startsWith('DELETE ')),6000);
  {const m=mine(s)[0]||{},iPost=s.log.indexOf('POST /lol-perks/v1/pages'),iDel=s.log.findIndex(x=>x.startsWith('DELETE /lol-perks/v1/pages/'));
   check('A: room: new rune page posted before old one deleted',iPost>=0&&iDel>iPost&&s.log[iDel]=='DELETE /lol-perks/v1/pages/'+oldA&&m.id!=oldA&&m.current&&m.isValid&&s.pages.some(p=>p.id==1),s.log)}
  const idA=mine(s)[0].id;
  // B: no room: update the hexlite page in place, then select it; no delete.
  await step('pack');await step('clear');
  await step('lobby');await step('select');await step('hover?c=266');await step('lock');
  s=await until(s=>mine(s).some(p=>p.name=='Hexlite: Aatrox Top')&&s.log.includes('PUT /lol-perks/v1/currentpage'),6000);
  {const m=mine(s),pg=m[0]||{},iPut=s.log.indexOf('PUT /lol-perks/v1/pages/'+pg.id),iCur=s.log.indexOf('PUT /lol-perks/v1/currentpage');
   check('B: full: hexlite page updated then selected, no delete',m.length==1&&pg.id==idA&&pg.selectedPerkIds&&pg.selectedPerkIds.length==9&&pg.current&&pg.isValid&&iPut>=0&&iCur>iPut&&!s.log.some(x=>x.startsWith('DELETE ')||x.startsWith('POST ')),s.log)}
  const idB=(mine(s)[0]||{}).id;
  // C: player edited the page; same champion and lane again keeps the edit and only selects it.
  await step('edit');await step('clear');
  await step('lobby');await step('select');await step('hover?c=266');await step('lock');
  s=await until(s=>s.log.includes('PUT /lol-perks/v1/currentpage'),6000);
  {const pg=mine(s)[0]||{};
   check('C: edited hexlite page kept, only selected',pg.id==idB&&pg.name=='Hexlite: Aatrox Top'&&pg.selectedPerkIds&&pg.selectedPerkIds[1]==9999&&s.log.includes('PUT /lol-perks/v1/currentpage')&&!s.log.some(x=>x.startsWith('PUT /lol-perks/v1/pages/')||x.startsWith('POST ')||x.startsWith('DELETE ')),{pg,log:s.log})}
  // D: creating a page fails: previous hexlite page stays, item set still imported.
  await step('room');await step('norunes');await step('clear');
  await step('lobby');await step('select');await step('hover?c=22');await step('lock');
  s=await until(s=>s.log.includes('POST /lol-perks/v1/pages')&&s.sets.itemSets.some(x=>x.title=='Hexlite: Ashe Top'),6000);
  await step('runes');
  {const old=s.pages.find(p=>p.id==idB);
   check('D: failed new page keeps old page, item set still set',old&&old.name=='Hexlite: Aatrox Top'&&old.selectedPerkIds&&old.selectedPerkIds[1]==9999&&s.log.includes('POST /lol-perks/v1/pages')&&s.log.includes('PUT /lol-item-sets/v1/item-sets/42/sets')&&!s.log.some(x=>x.startsWith('DELETE '))&&s.sets.itemSets.some(x=>x.title=='Hexlite: Ashe Top'),{old,log:s.log,sets:s.sets})}
  for(const x of ps())try{process.kill(x.id)}catch{}
  // The same champion again with OP.GG out of reach: the saved build has to do.
  for(const f of fs.readdirSync('data/hexlite/builds'))fs.writeFileSync('data/hexlite/builds/'+f,fs.readFileSync('data/hexlite/builds/'+f,'utf8').replace(/^\d+/,t=>t-3*86400));
  await step('lobby');for(const x of (await step('state')).pages.filter(p=>p.name.startsWith('Hexlite')))await step('drop?id='+x.id);
  spawn(exe,['--tray'],{env:{...env,HEXLITE_OPGG_URL:'http://127.0.0.1:1'},detached:true,stdio:'ignore'}).unref();await until(s=>s.clients==1);
  await step('select');await step('hover?c=22');await step('lock');s=await until(s=>mine(s).length);check('OP.GG down: imports the saved build',mine(s).length==1&&mine(s)[0].name=='Hexlite: Ashe Top',s.pages);
  for(const x of ps())try{process.kill(x.id)}catch{}
  fake.kill();console.log(bad?bad+' FAILED':'ALL PASS');process.exit(bad)
})().catch(e=>{console.error(e);for(const x of ps())try{process.kill(x.id)}catch{};fake.kill();process.exit(1)});
