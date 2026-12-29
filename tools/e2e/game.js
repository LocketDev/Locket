// The marks over the game (F16) without League: a stand-in game on a hidden desktop, and pictures of what Locket
// shows over it in target/x/. Run it with `./x.cmd game`. Pictures saved as seed/loading.png, playing, tab, late and
// late-tab.png (1920x1080, HUD size 0.6732, which draws at 0.8889) go behind them. What it can't tell: whether real League looks like that picture.
const fs=require('fs'),path=require('path'),t=require('./kit.js')('data-game',true),{step,sleep,until,untilPs,check,ps,start}=t;
const cfg=mode=>fs.writeFileSync('League/Config/game.cfg',`[General]\nWindowMode=${mode}\n[HUD]\nGlobalScale=0.6732\n`);
const out=path.resolve('../../target/x'),back=n=>fs.existsSync(`${t.seed}/${n}.png`)?path.resolve(`${t.seed}/${n}.png`):null;
t.run(async()=>{
  for(const f of ['plan.json','playing.json','history.json','picks.json','borderless.txt','marks-pos.json','graph-pos.json'])fs.rmSync(t.home+'/'+f,{force:true});
  fs.writeFileSync(t.home+'/settings.json','{"show":true,"popup":true}');cfg(0);
  const mode=()=>fs.readFileSync('League/Config/game.cfg','utf8').match(/WindowMode=(\d)/)[1];
  const stage=await t.stage(),marks=l=>l.filter(w=>w.what=='locket-panel'&&w.lit>20);
  const see=async(name,bg,f,ms=8000)=>{const file=path.join(out,`game-${name}.png`),from=Date.now();let l;do{await sleep(300);l=marks(await stage('shot',file,...(bg?[bg]:[])))}while(!f(l)&&Date.now()-from<ms);console.log('picture:',file,l.length,'marks');return l};
  // Before any game: the first start takes League out of full screen by itself, and the second leaves what the player chose.
  start([]);await until(s=>s.clients==1);for(let i=0;i<60&&mode()!='2';i++)await sleep(50);check('the first start sets League to Borderless',mode()=='2',mode());
  await t.stop();await until(s=>!s.clients);cfg(0);start([]);await until(s=>s.clients==1);await sleep(2000);check('only once',mode()=='0',mode());await t.stop();await until(s=>!s.clients);
  check('a stand-in game opens',await stage('open',1920,1080)=='ok');
  // The very first run: once your champions are ready, the first screen is laid out as it is from then on.
  if(!fs.existsSync(t.home+'/builds/pool.txt')){start();const asked=async()=>(await t.opgg()).asked.length;for(let i=0,n=0,quiet=0;i<80&&quiet<8;i++){await sleep(500);const now=await asked();quiet=now&&now==n?quiet+1:0;n=now}await t.stop();await until(s=>!s.clients)}
  // The first screen offers to take League out of full screen.
  start([]);await until(s=>s.clients==1);await sleep(2500);/* the profile and art push the button down once they're there */await stage('shot',path.join(out,'game-full-screen.png'));await stage('click',886,292);for(let i=0;i<40&&mode()!='2';i++)await sleep(50);
  check('Use Borderless changes League\'s setting',mode()=='2',mode());await stage('shot',path.join(out,'game-switched.png'));await t.stop();cfg(0);
  start();await until(s=>s.clients==1);
  await step('ten');await step('select?pos=middle');await until(s=>s.clients==1);let order=[];for(let i=0;i<40;i++){order=await stage('order');if(order[0]=='RuneWindow')break;await sleep(100)};
  check('champ select puts the window on top',order[0]=='RuneWindow',order);
  await step('hover?c=127');await step('foe?c=516,64,157,51,267');await step('lock');
  const s=await until(s=>s.pages.some(p=>/Lissandra/.test(p.name)));check('the build is imported',s.pages.some(p=>/Lissandra/.test(p.name)),s.pages);await sleep(1500);
  await step('game');await sleep(2500);let p=await ps();check('the window stays for the game',p.length==1&&p[0].mode=='--open',p);let l=marks(await stage('shot',path.join(out,'game-covered.png')));
  check('League in full screen: nothing is drawn',!l.length,l);
  await stage('front');cfg(2);l=await see('loading',back('loading'),l=>l.length>=5,12000);check('loading screen: marks once it is Borderless',l.length>=5,l);
  check('they are inside the game',l.every(w=>w.x>=0&&w.y>=0&&w.x+w.w<=1920&&w.y+w.h<=1080),l);
  // Told apart by place, not by number: the loading screen's ten can still be up for a moment. While playing nothing is in
  // the middle, the objective timers are a short strip at the top, the curve is at the top left, and with Tab the tall column of gold leads and your minions are in the middle.
  const strip=l=>l.filter(w=>w.y<60&&w.w>=120&&w.h<40),middle=l=>l.filter(w=>w.x>300&&w.y>100&&w.y<850),hud=l=>l.length>=3&&strip(l).length==1&&!middle(l).length,board=l=>middle(l).length==2&&middle(l).some(w=>w.h>300)&&middle(l).some(w=>w.h<40&&w.x<800)/* minions, once they've been counted twice */;
  await step('start?lane=jungle');l=await see('playing',back('playing'),hud);check('playing: marks, and the loading screen\'s are gone',hud(l),l);
  check('the objective timers sit under the score',strip(l).length==1&&strip(l)[0].y>=34&&strip(l)[0].x>1492&&strip(l)[0].x+strip(l)[0].w<=1767,strip(l));
  await stage('title','Tab');l=await see('tab',back('tab'),board);check('Tab brings the scoreboard marks',board(l),l);
  await stage('title','');l=await see('after-tab',null,hud);check('and they go with it',hud(l),l);
  // At 22:10 in the middle lane: four timers, and with Tab a mark on the three enemies that heal.
  const heals=l=>l.filter(w=>w.x>960&&w.y>300&&w.h>300&&w.w<100);
  await step('start?late');l=await see('late',back('late'),l=>strip(l).some(w=>w.w>250)&&l.length==2);check('late: an inhibitor, the Baron\'s buff, the dragon and the cannon wave',strip(l).some(w=>w.w>250&&w.x+w.w<=1767)&&l.length==2,l);
  await stage('title','Tab');l=await see('late-tab',back('late-tab'),l=>heals(l).length==1);check('Tab marks who heals',heals(l).length==1,l);await stage('title','');await step('start?lane=jungle');
  // The next item was dragged to the lower left corner, and is there from the start.
  await t.stop();await until(s=>!s.clients);fs.writeFileSync(t.home+'/marks-pos.json','{"21":[0,1]}');start();await until(s=>s.clients==1);l=await see('tray',null,hud);check('the tray alone shows them too',hud(l),l);
  check('a mark starts where it was dragged',l.some(w=>w.x==0&&w.y+w.h==1080),l);
  start([]);p=await untilPs(p=>p.length==1&&p[0].mode=='--open');check('opened during the game',p.length==1&&p[0].mode=='--open',p);
  l=await see('with-window',null,l=>l.length>=1);check('the marks stay while the window is open',l.length>=1,l);
  await step('over');l=await see('game-over',null,l=>!l.length,5000);check('the game is over: no marks left',!l.length,l);
  // The sliders at the top, then the red button at the bottom left of Settings.
  await step('lobby');await sleep(1500);await stage('click',820,26);await sleep(1500);await stage('shot',path.join(out,'game-settings.png'));
  p=await ps();check('Settings is open, Locket runs',p.length==1,p);await stage('click',110,821);p=await untilPs(p=>!p.length);check('Quit ends it, tray and all',!p.length,p);
});
