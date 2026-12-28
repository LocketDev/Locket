// What run.js and game.js share: a throwaway League folder, the fake client and a hexlite of our own.
// It runs as hexlite-test.exe with HEXLITE_TEST set, so the player's hexlite can stay open beside it.
const path=require('path'),fs=require('fs'),https=require('https'),{spawn,execSync,execFileSync}=require('child_process');
const from=path.resolve(process.argv[2]);process.chdir(__dirname);
module.exports=(data,keep)=>{
  const home=process.cwd()+'/'+data,env={...process.env,HEXLITE_TEST:'1',HEXLITE_LEAGUE_DIR:process.cwd()+'/League',LOCALAPPDATA:home};
  if(!keep)fs.rmSync(data,{recursive:true,force:true});fs.mkdirSync(data+'/hexlite',{recursive:true});
  fs.rmSync('League',{recursive:true,force:true});fs.mkdirSync('League/Config',{recursive:true});
  // Saved names and icons, so the test needs no downloads. Not in git; without it the app fetches them, and a run that
  // passes keeps them for the next. FRESH=1 leaves the icons out: a pick right after installing. FRESH=new leaves only the
  // runes, faces, items and spells, which are fetched while nothing is going on: a champion that isn't one of yours.
  // A worktree has none, and uses the main checkout's.
  const seed=(()=>{if(fs.existsSync('seed'))return 'seed';try{const main=path.dirname(path.resolve(execFileSync('git',['rev-parse','--git-common-dir']).toString().trim()))+'/tools/e2e/seed';return fs.existsSync(main)?main:'seed'}catch{return 'seed'}})();
  if(fs.existsSync(seed)&&(!keep||!fs.existsSync(data+'/hexlite/patch.txt')))fs.cpSync(seed,data,{recursive:true,filter:f=>{const i=f.slice(seed.length).split(/[\\/]icons[\\/]?/)[1];return !process.env.FRESH||i===undefined||process.env.FRESH=='new'&&(!i||/perk-images|img_champion_[^c]|img_item_|Summoner|^patch/.test(i))}});
  // Icons are kept as large as the last windows drew them, so another SIZE has its own: its first run makes them, as after resizing the window.
  const drawn=data+'/hexlite/icons/ready.bin',sized=seed+'/ready-'+process.env.SIZE+'.bin',other=process.env.SIZE&&!process.env.FRESH&&!keep;
  if(other&&fs.existsSync(sized))fs.copyFileSync(sized,drawn);
  const saved=dir=>{try{return fs.readdirSync(dir+'/hexlite/icons')}catch{return[]}},had=saved(data).length;
  const save=()=>{try{const v=fs.readFileSync(data+'/hexlite/patch.txt','utf8');fs.mkdirSync(seed+'/hexlite',{recursive:true});for(const x of ['icons',v,'patch.txt'])fs.cpSync(data+'/hexlite/'+x,seed+'/hexlite/'+x,{recursive:true,filter:f=>!process.env.SIZE||!f.endsWith('ready.bin')})}catch(e){console.log('names and icons not kept:',e.message)}};
  // A link, so it takes no room; a copy where the disk can't.
  const exe=home+'/hexlite-test.exe';fs.rmSync(exe,{force:true});try{fs.linkSync(from,exe)}catch{fs.copyFileSync(from,exe)}
  // A throwaway certificate for 127.0.0.1, made on first use.
  if(!fs.existsSync('key.pem'))execSync('openssl req -x509 -newkey rsa:2048 -nodes -days 3650 -subj "/CN=127.0.0.1" -keyout key.pem -out cert.pem',{stdio:'ignore',env:{...process.env,MSYS_NO_PATHCONV:'1',PATH:process.env.PATH+';C:\\Program Files\\Git\\usr\\bin;C:\\Program Files\\Git\\mingw64\\bin'}});
  // OP.GG is in a process of its own.
  for(const f of ['port.txt','opgg-port.txt'])fs.rmSync(f,{force:true});const opgg=spawn('node',['opgg.js'],{stdio:'inherit'}),opggUrl=()=>'http://127.0.0.1:'+fs.readFileSync('opgg-port.txt','utf8').trim();
  // Without a seed, as on GitHub: Riot's names first, else the app downloads them in the middle of the first checks.
  const names=async()=>{const cdn='https://ddragon.leagueoflegends.com',get=async p=>(await fetch(cdn+p,{signal:AbortSignal.timeout(20000)})).text(),v=JSON.parse(await get('/api/versions.json'))[0],dir=data+'/hexlite/';fs.mkdirSync(dir+v,{recursive:true});
    await Promise.all(['champion.json','summoner.json','runesReforged.json'].map(async f=>{const b=await get(`/cdn/${v}/data/en_US/${f}`);JSON.parse(b);fs.writeFileSync(dir+v+'/'+f,b)}));fs.writeFileSync(dir+'patch.txt',v)};
  const fake=spawn('node',['fake.js'],{stdio:'inherit'}),sleep=ms=>new Promise(r=>setTimeout(r,ms));
  const step=s=>new Promise((ok,no)=>https.get({host:'127.0.0.1',port:+fs.readFileSync('port.txt'),path:'/_do/'+s,rejectUnauthorized:false,agent:false},r=>{let b='';r.on('data',d=>b+=d).on('end',()=>ok(JSON.parse(b)))}).on('error',no));
  // Our hexlites, from one helper that stays: a new PowerShell for every look took a second.
  let eyes;const ps=async()=>{const{p,next}=await(eyes??=t.helper('ps.ps1',JSON.parse));p.stdin.write('\n');return next()};
  const stop=async()=>{for(const x of await ps())try{process.kill(x.id)}catch{}};
  const untilPs=async(f,ms=5000)=>{const from=Date.now();let p=await ps();while(!f(p)&&Date.now()-from<ms){await sleep(100);p=await ps()}return p};
  const t={bad:0,home:home+'/hexlite',seed,env,exe,sleep,step,ps,stop,untilPs,
    check(n,ok,x){console.log(ok?'PASS':'FAIL',n,ok?'':JSON.stringify(x));if(!ok)t.bad++},
    async until(f,ms=15000){const from=Date.now();let s;while(Date.now()-from<ms){s=await step('state');if(f(s))return s;await sleep(200)}return s},
    start:(args=['--tray'],more={})=>spawn(exe,args,{env:{...env,...more},detached:true,stdio:'ignore'}).unref(),
    async run(f){try{const up=f=>{try{return+fs.readFileSync(f,'utf8')>0}catch{return false}};for(let i=0;i<200&&!(up('port.txt')&&up('opgg-port.txt'));i++)await sleep(100);env.HEXLITE_GAME_URL='https://127.0.0.1:'+fs.readFileSync('port.txt','utf8').trim();env.HEXLITE_OPGG_URL=opggUrl();
      if(!fs.existsSync(data+'/hexlite/patch.txt'))await names();await f();
      const{unknown}=await t.opgg();t.check('OP.GG is asked the way the saved answers were (else run it once with RECORD=1)',!unknown.length,unknown)}catch(e){console.error('FAIL',e);t.bad++}
      await stop();fake.kill();opgg.kill();if(other&&fs.existsSync(drawn))fs.copyFileSync(drawn,sized);if(!t.bad&&!keep)save();console.log(t.bad?t.bad+' FAILED':'ALL PASS');process.exit(t.bad?1:0)},
    /// What OP.GG was asked so far, and what it was never asked before in that way.
    opgg:async()=>(await fetch(opggUrl()+'/_asked')).json(),
    /// How many pictures the app had to download so far.
    fetched:()=>saved(data).length-had,
    /// A PowerShell script that answers a line with a line.
    async helper(file,read){const p=spawn('powershell',['-NoProfile','-ExecutionPolicy','Bypass','-File',file],{stdio:['pipe','pipe','inherit']}),waiting=[],said=[];
      require('readline').createInterface({input:p.stdout}).on('line',l=>{let v;try{v=read(l)}catch{return}waiting.length?waiting.shift()(v):said.push(v)});
      const next=()=>said.length?Promise.resolve(said.shift()):new Promise(r=>waiting.push(r));await next();return{p,next}},
    /// Seconds of processor time a process has used: see clock.ps1.
    async clock(){const{p,next}=await t.helper('clock.ps1',l=>l);return id=>{p.stdin.write(id+'\n');return next().then(Number)}},
    /// The stand-in game and the eyes on the hidden desktop: see stage.ps1.
    async stage(){const{p,next}=await t.helper('stage.ps1',JSON.parse);
      return async(...c)=>{p.stdin.write(c.join('|')+'\n');const v=await next();if(v&&v.error)throw Error(c[0]+': '+v.error);return v}}};
  return t;
};
