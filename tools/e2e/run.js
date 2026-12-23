// End to end: drives fake.js and the real exe, checks what the client received.
// Run it with `./x.cmd e2e`. It stops every hexlite.exe when it ends, so x.cmd refuses while one is open.
process.chdir(__dirname);
const {spawn,execSync}=require('child_process'),https=require('https'),fs=require('fs');
const exe=process.argv[2],env={...process.env,HEXLITE_LEAGUE_DIR:process.cwd()+'/League',LOCALAPPDATA:process.cwd()+'/data'};
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
fs.rmSync('data',{recursive:true,force:true});fs.mkdirSync('data/hexlite',{recursive:true});fs.mkdirSync('League',{recursive:true});
// Saved names and icons, so the test needs no downloads. Not in git; without it the app fetches them.
if(fs.existsSync('seed'))fs.cpSync('seed','data',{recursive:true});
// A throwaway certificate for 127.0.0.1, made on first use.
if(!fs.existsSync('key.pem'))execSync('openssl req -x509 -newkey rsa:2048 -nodes -days 3650 -subj "/CN=127.0.0.1" -keyout key.pem -out cert.pem',{stdio:'ignore',env:{...process.env,MSYS_NO_PATHCONV:'1',PATH:process.env.PATH+';C:\\Program Files\\Git\\usr\\bin;C:\\Program Files\\Git\\mingw64\\bin'}});
fs.rmSync('League/lockfile',{force:true});
const fake=spawn('node',['fake.js'],{stdio:'inherit'});
const step=s=>new Promise((ok,no)=>https.get({host:'127.0.0.1',port:+fs.readFileSync('port.txt'),path:'/_do/'+s,rejectUnauthorized:false},r=>{let b='';r.on('data',d=>b+=d).on('end',()=>ok(JSON.parse(b)))}).on('error',no));
const ps=()=>{try{return JSON.parse('['+execSync(`powershell -NoProfile -Command "Get-CimInstance Win32_Process -Filter \\"name='hexlite.exe'\\" | % { $p=Get-Process -Id $_.ProcessId; @{id=$_.ProcessId;mode=($_.CommandLine -split ' ')[-1];cpu=$p.CPU;mb=[math]::Round($p.PrivateMemorySize64/1MB,1);ws=[math]::Round($p.WorkingSet64/1MB,1);threads=$p.Threads.Count} | ConvertTo-Json -Compress }"`).toString().trim().split(/\r?\n/).filter(Boolean).join(',')+']')}catch(e){return []}};
let bad=0;const check=(n,ok,x)=>{console.log(ok?'PASS':'FAIL',n,ok?'':JSON.stringify(x));if(!ok)bad++};
const until=async(f,ms=15000)=>{const t=Date.now();let s;while(Date.now()-t<ms){s=await step('state');if(f(s))return s;await sleep(200)}return s};
const mine=s=>s.pages.filter(p=>p.name.startsWith('hexlite'));
(async()=>{
  await sleep(800);spawn(exe,['--tray'],{env,detached:true,stdio:'ignore'}).unref();
  let s=await until(s=>s.clients==1);check('tray watcher connects',s.clients==1,s);
  let p=ps();check('one process, tray mode',p.length==1&&p[0].mode=='--tray',p);
  await step('select');await sleep(3500);p=ps();check('champ select opens the window, watcher gone',p.length==1&&p[0].mode=='--window',p);
  await until(s=>s.clients==1);await step('hover?c=266');await sleep(2500);s=await step('state');check('hovering imports nothing',mine(s).length==0,s.pages);
  await step('lock');s=await until(s=>mine(s).length&&s.sets.itemSets.length==2&&s.spells[1]==4);
  check('runes: 9 perks, current',mine(s).length==1&&mine(s)[0].selectedPerkIds.length==9&&mine(s)[0].current,s.pages);
  check('own page and set kept',s.pages.some(p=>p.id==1)&&s.sets.itemSets.some(x=>x.title=='My own set'),s);
  check('item set for champion',s.sets.itemSets.some(x=>x.title=='hexlite Aatrox top'&&x.associatedChampions[0]==266&&x.blocks.length>=4),s.sets);
  check('flash stays on D',s.spells[0]==4,s.spells);
  await step('clear');await step('spam');await sleep(800);s=await step('state');check('repeated events do nothing',s.log.length==0,s.log);
  {const a=ps()[0];await sleep(8000);const b=ps()[0];console.log('window',b,'startup+import cpu s:',a.cpu,'idle cpu s over 8 s:',(b.cpu-a.cpu).toFixed(3))}
  await step('game');await sleep(3500);p=ps();check('game start: back to tray only',p.length==1&&p[0].mode=='--tray',p);
  await until(s=>s.clients==1);const a=ps()[0];await sleep(15000);const b=ps()[0];console.log('in game (tray)',b,'cpu seconds used over 15 s:',(b.cpu-a.cpu).toFixed(3));
  await step('lobby');await step('select?mode=ARAM&pos=');await sleep(3500);await until(s=>s.clients==1);await step('hover?c=22');
  s=await until(s=>mine(s).some(p=>p.name=='hexlite Ashe aram'));check('ARAM imports without a lock; old page replaced',mine(s).length==1&&mine(s)[0].name=='hexlite Ashe aram',s.pages);
  await step('lobby');await step('full');await step('select');await sleep(800);await step('hover?c=145');await step('lock');await sleep(4000);s=await step('state');
  check('full rune pages: own page untouched, items still set',s.pages.length==1&&s.pages[0].id==1&&s.sets.itemSets.some(x=>x.title.includes("Kai'Sa")),s);
  for(const x of ps())try{process.kill(x.id)}catch{}
  fs.writeFileSync('data/hexlite/settings.json','{"runes":true,"items":true,"spells":false,"popup":false}');await step('lobby');spawn(exe,['--tray'],{env,detached:true,stdio:'ignore'}).unref();
  await sleep(1500);s=await step('state');s.pages.length;await step('room');await step('select');await step('hover?c=22');await step('lock');s=await until(s=>mine(s).length);p=ps();
  check('popup off: tray imports by itself, no window',mine(s).length==1&&p.length==1&&p[0].mode=='--tray',{p,pages:s.pages});
  for(const x of ps())try{process.kill(x.id)}catch{}
  fake.kill();console.log(bad?bad+' FAILED':'ALL PASS');process.exit(bad)
})().catch(e=>{console.error(e);for(const x of ps())try{process.kill(x.id)}catch{};fake.kill();process.exit(1)});
