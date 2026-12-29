// A stand-in for the League client: HTTPS + websocket on 127.0.0.1, driven by GET /_do/<step>.
const https=require('https'),crypto=require('crypto'),fs=require('fs');
const PASS='secret',AUTH='Basic '+Buffer.from('riot:'+PASS).toString('base64');
let phase='None',socks=[],log=[],nextId=100;
let pages=[{id:1,name:'My own page',isDeletable:true}],sets={accountId:7,timestamp:0,itemSets:[{title:'My own set',uid:'x'}]};
let champ=0,done=false,pos='top',spells=[4,14],mode='CLASSIC',owned=3,norunes=false,foes=[],mates=[],banning=false,gameId=500;
// What it's the player's turn for (declare, ban, lock or nothing), whom a teammate shows, who's banned, and everything Locket ever did about it.
let turn='',wanted=0,banned=[],acts=[],ready=null;
// A Swiftplay lobby: two champions, their runes as text inside the text.
const DEALT={145:'Kaisa',222:'Jinx',412:'Thresh'};
let two=null;const slot=(championId,positionPreference)=>({championId,skinId:championId*1000,positionPreference,perks:JSON.stringify({perkIds:[8112],perkStyle:8100,perkSubStyle:8300}),spell1:4,spell2:14});
const lobby=()=>two?{gameConfig:{queueId:480,gameMode:'SWIFTPLAY'},localMember:{playerSlots:two}}:{gameConfig:{queueId:420,gameMode:'CLASSIC'},localMember:{playerSlots:[]}};
// A whole game of ten for game.js: it loads until `start`.
let ten=false,began=0,jungle=false;const TEN=[['Camille',164,[1055,3078]],['Vi',254,[3134,1001]],['Lissandra',127,[1056,3802,1001,2003]],['Jinx',222,[1055,1037,1001]],['Thresh',412,[3067,1001]],['Ornn',516,[1054,3068,1001]],['LeeSin',64,[3044,1001,1036]],['Yasuo',157,[1055,3134,2003]],['Caitlyn',51,[1055,1037,1001,1036]],['Nami',267,[1001,1028]]],LANES=['TOP','JUNGLE','MIDDLE','BOTTOM','UTILITY'];
// The same ten at 22:10: their middle inhibitor fell and your jungler took the Baron and a dragon, and three of them have items that heal.
let late=false;const BAGS=[[3078,3047,3053],[3071,3111,1036],[3118,3020,4645,3340],[3031,3006,3085],[3190,3009],[3068,3047,3075],[3071,3111],[3153,3006,3031],[3072,3006,3031],[6617,3158]];
const EARLY=[{EventName:'DragonKill',EventTime:300,KillerName:'LeeSin',DragonType:'Hextech'}],LATE=[{EventName:'InhibKilled',EventTime:1250,KillerName:'Jinx',InhibKilled:'Barracks_T2_C1'},{EventName:'DragonKill',EventTime:1270,KillerName:'Vi',DragonType:'Fire'},{EventName:'BaronKill',EventTime:1280,KillerName:'Vi'}];
const everyone=()=>TEN.map(([c,,early],i)=>[c,,late?BAGS[i]:early]).map(([c,,items],i)=>({riotId:c+'#1',riotIdGameName:c,summonerName:c+'#1',rawChampionName:'game_character_displayname_'+c,team:i<5?'ORDER':'CHAOS',position:LANES[jungle&&(i==1||i==2)?3-i:i%5],isDead:false,items:items.map((x,n)=>({itemID:x,count:1,slot:x==3340?6:n})),scores:{creepScore:late?180:Date.now()-began>2500?60:50}}));
const session=()=>({localPlayerCellId:1,timer:{phase:turn=='declare'?'PLANNING':'BAN_PICK'},bans:{myTeamBans:banned,theirTeamBans:[]},theirTeam:foes.map((c,i)=>({cellId:5+i,championId:c,summonerName:'Someone '+i})),myTeam:[{cellId:1,championId:champ,assignedPosition:pos,spell1Id:spells[0],spell2Id:spells[1],selectedSkinId:champ*1000},...mates.map((c,i)=>({cellId:2+i,championId:c,assignedPosition:['jungle','bottom'][i],spell1Id:4,spell2Id:14,selectedSkinId:c*1000})),...(wanted?[{cellId:4,championId:0,championPickIntent:wanted,assignedPosition:'jungle'}]:[])],
  actions:mode=='ARAM'?[]:[[{id:1,actorCellId:1,type:'ban',completed:!banning,isInProgress:turn=='ban',championId:0}],[{id:2,actorCellId:1,type:'pick',completed:done,isInProgress:turn=='lock',championId:champ},...mates.map((c,i)=>({actorCellId:2+i,type:'pick',completed:true,championId:c}))]]});
function frame(s){const b=Buffer.from(s);let h;if(b.length<126)h=Buffer.from([0x81,b.length]);else{h=Buffer.alloc(4);h[0]=0x81;h[1]=126;h.writeUInt16BE(b.length,2)}return Buffer.concat([h,b])}
const emit=(uri,data)=>socks.forEach(s=>s.write(frame(JSON.stringify([8,'x',{uri,eventType:'Update',data}]))));
// The client tells of every change to rune pages, whoever made it.
const told=()=>emit('/lol-perks/v1/pages',pages);
const steps={
  ten(){ten=true;began=0}, /* you and your jungler can have swapped */ start(q){jungle=q.get('lane')=='jungle';late=q.has('late');began=Date.now()},
  select(q){mode=q.get('mode')||'CLASSIC';pos=q.has('pos')?q.get('pos'):'top';champ=0;foes=[];mates=[];banning=q.has('ban');done=false;turn='';wanted=0;banned=[];phase='ChampSelect';emit('/lol-gameflow/v1/gameflow-phase',phase);emit('/lol-champ-select/v1/session',session())},
  hover(q){champ=+q.get('c');emit('/lol-champ-select/v1/session',session())},
  turn(q){turn=q.get('for')||'';banning=turn=='declare'||turn=='ban';emit('/lol-champ-select/v1/session',session())},
  wants(q){wanted=+q.get('c');emit('/lol-champ-select/v1/session',session())},
  gone(q){banned.push(+q.get('c'));emit('/lol-champ-select/v1/session',session())},
  lock(){done=true;emit('/lol-champ-select/v1/session',session())},
  foe(q){foes=q.get('c').split(',').map(Number);emit('/lol-champ-select/v1/session',session())},
  // Your jungler and bot laner have locked in.
  mates(q){mates=q.get('c').split(',').map(Number);emit('/lol-champ-select/v1/session',session())},
  // A match is found; `said` is what the player answered themselves.
  found(q){ready={state:'InProgress',playerResponse:q.get('said')||'None'};phase='ReadyCheck';emit('/lol-gameflow/v1/gameflow-phase',phase)},
  over(){phase='EndOfGame';emit('/lol-gameflow/v1/gameflow-phase',phase)},
  spam(){for(let i=0;i<50;i++)emit('/lol-champ-select/v1/session',session())},
  game(){phase='InProgress';emit('/lol-gameflow/v1/gameflow-phase',phase)},
  lobby(){two=null;phase='Lobby';emit('/lol-gameflow/v1/gameflow-phase',phase);emit('/lol-lobby/v2/lobby',lobby())},
  swift(){mode='SWIFTPLAY';two=[slot(266,'TOP'),slot(145,'BOTTOM')];phase='Lobby';emit('/lol-gameflow/v1/gameflow-phase',phase);emit('/lol-lobby/v2/lobby',lobby())},
  // The queue is over: the second champion it is, and champ select lasts a moment.
  deal(q){champ=two[1].championId;foes=q.get('c').split(',').map(Number);phase='ChampSelect';emit('/lol-gameflow/v1/gameflow-phase',phase);emit('/lol-champ-select/v1/session',session());emit('/lol-lobby/v2/lobby',null)},
  drop(q){pages=pages.filter(p=>p.id!=q.get('id'));told()},
  // What a player does in League's rune menu: select a page, change a rune on it, name it.
  use(q){pages.forEach(p=>p.current=p.id==q.get('id'));told()},
  tune(q){pages.find(p=>p.id==q.get('id')).selectedPerkIds[+q.get('at')]=+q.get('to');told()},
  name(q){pages.find(p=>p.id==q.get('id')).name=q.get('to');told()},
  room(){owned=3}, full(){owned=1;pages=pages.filter(p=>p.id==1)}, pack(){owned=pages.length},
  edit(){const p=pages.find(x=>x.name.startsWith('Locket'));if(p)p.selectedPerkIds[1]=9999},
  norunes(){norunes=true}, runes(){norunes=false}, clear(){log=[]}, state(){},
  // The client goes on, but hangs up on everyone who listens.
  cut(){socks.forEach(s=>s.destroy());socks=[]},
  // League closes, and starts again as another process.
  close(){fs.rmSync('League/lockfile',{force:true});steps.cut()}, launch(){lock()} };
let pid=0;const lock=()=>fs.writeFileSync('League/lockfile',`LeagueClient:${++pid}:${srv.address().port}:${PASS}:https`);
const srv=https.createServer({key:fs.readFileSync('key.pem'),cert:fs.readFileSync('cert.pem')},(q,r)=>{
  let b='';q.on('data',d=>b+=d).on('end',()=>{
    const u=new URL(q.url,'https://x'),J=(o,c=200)=>{r.writeHead(c,{'content-type':'application/json'});r.end(o===undefined?'':JSON.stringify(o))};
    if(u.pathname.startsWith('/_do/')){steps[u.pathname.slice(5)](u.searchParams);return J({phase,champ,pages,sets,spells,two,acts,clients:socks.length,log})}
    // Riot's in-game API, which has no password: top lane, killed early by the laner.
    if(u.pathname=='/liveclientdata/allgamedata'){if(phase!='InProgress')return J({message:'no game'},404);
      if(ten)return began?J({activePlayer:{riotId:'Lissandra#1',summonerName:'Lissandra#1',currentGold:late?3300:850,level:late?14:6,abilities:{Q:{abilityLevel:3},W:{abilityLevel:1},E:{abilityLevel:1},R:{abilityLevel:0}}},allPlayers:everyone(),
        // The enemy jungler took the first dragon: the next one is five minutes later, the grubs are up and the rest wait.
        events:{Events:[{EventName:'GameStart',EventTime:0},...(late?LATE:EARLY)]},
        gameData:{gameTime:(late?1330:492)+(Date.now()-began)/1000,gameMode:'CLASSIC',mapNumber:11}}):J({message:'loading'},404);
      const P=(name,c,team,position)=>({riotId:name+'#1',riotIdGameName:name,summonerName:name+'#1',rawChampionName:'game_character_displayname_'+c,team,position,isDead:false,items:[{itemID:1055,count:1,slot:0}],scores:{creepScore:30}});
      return J({activePlayer:{riotId:'Me#1',summonerName:'Me#1',currentGold:500,level:3,abilities:{Q:{abilityLevel:1},W:{abilityLevel:0},E:{abilityLevel:1},R:{abilityLevel:0}}},// In Swiftplay it's whoever was dealt, as the client says too.
        allPlayers:mode=='SWIFTPLAY'?[P('Me',DEALT[champ],'ORDER','BOTTOM'),...foes.map((c,i)=>P('Someone '+i,DEALT[c],'CHAOS',LANES[4-i]))]:[P('Me','Aatrox','ORDER','TOP'),P('Someone','Darius','CHAOS','TOP')],
        events:{Events:[{EventName:'ChampionKill',EventTime:200,KillerName:mode=='SWIFTPLAY'?'Someone 0':'Someone',VictimName:'Me'}]},gameData:{gameTime:300,gameMode:mode=='SWIFTPLAY'?mode:'CLASSIC',mapNumber:11}})}
    // The same player alone, asked for between two of those.
    if(u.pathname=='/liveclientdata/activeplayer')return phase!='InProgress'||ten&&!began?J({message:'no game'},404):J(ten?{currentGold:late?3300:850,level:late?14:6}:{currentGold:500,level:3});
    if(q.headers.authorization!==AUTH)return J({message:'no auth'},403);
    log.push(q.method+' '+u.pathname);const body=b?JSON.parse(b):null,p=u.pathname;
    if(p=='/lol-gameflow/v1/gameflow-phase')return J(phase);
    if(p=='/lol-gameflow/v1/session')return J({gameData:{queue:{gameMode:mode,mapId:mode=='ARAM'?12:11},...(phase=='InProgress'&&ten?{teamOne:TEN.slice(0,5).map(([,c],i)=>({championId:c,puuid:'p-a'+i})),teamTwo:TEN.slice(5).map(([,c],i)=>({championId:c,puuid:'p-b'+i}))}:phase=='InProgress'?{teamOne:[{championId:champ,puuid:'p-me',summonerName:'Me',selectedPosition:two?'BOTTOM':undefined}],teamTwo:foes.map((c,i)=>({championId:c,puuid:'p-foe'+i,summonerName:'Someone',selectedPosition:two?LANES[4-i]:undefined}))}:{})}});
    if(p.startsWith('/lol-ranked/v1/ranked-stats/'))return J({queueMap:{RANKED_SOLO_5x5:{tier:'EMERALD',division:'IV',wins:180,losses:131}}});
    // Two of them have what Locket keeps, from before it was there.
    if(p.startsWith('/lol-match-history/v1/games/'))return J({participants:[86,254,127,222,412,516,64,157,51,267].map((c,i)=>({championId:c,teamId:i<5?100:200,spell1Id:4,spell2Id:i%5==1?11:14})),participantIdentities:[{player:{gameName:'Someone',puuid:'p-foe9'}}]});
    if(p.startsWith('/lol-match-history/v1/products/lol/'))return J({games:{games:Array.from({length:20},(_,i)=>({...(i<2?{gameId:300-i,gameCreation:Date.now()-(i+1)*864e5,queueId:420,gameType:'MATCHED_GAME',gameVersion:'16.24.1'}:{}),gameMode:'CLASSIC',gameDuration:1800,participants:[{championId:i<2?86:122,teamId:100,stats:{win:i%2==0,totalMinionsKilled:200,neutralMinionsKilled:4}}]}))}});
    if(p.startsWith('/lol-matchmaking/v1/ready-check')){if(phase!='ReadyCheck')return J({message:'Not attached to a matchmaking queue.'},404);if(q.method=='POST'){ready.playerResponse='Accepted';return J(undefined,204)}return J(ready)}
    if(p=='/lol-champ-select/v1/session')return phase=='ChampSelect'?J(session()):J({message:'No active delegate'},404);
    if(p.startsWith('/lol-champ-select/v1/session/actions/')&&q.method=='PATCH'){const id=+p.split('/').pop(),c=body.championId;acts.push([id==1?'ban':'pick',c,!!body.completed]);
      if(turn!=(id==1?'ban':body.completed?'lock':'declare')||banned.includes(c)||id==1&&c==wanted)return J({message:'Unable to process action change'},500);
      if(id==1){banned.push(c);banning=false;turn=''}else{champ=c;if(body.completed){done=true;turn=''}}
      emit('/lol-champ-select/v1/session',session());return J(undefined,204)}
    if(p=='/lol-summoner/v1/current-summoner')return J({summonerId:42,puuid:'p-me',gameName:'Tester',profileIconId:29,summonerLevel:87});
    if(p=='/lol-lobby/v2/lobby')return phase=='Lobby'?J(lobby()):J({message:'LOBBY_NOT_FOUND'},404);
    if(p=='/lol-lobby/v1/lobby/members/localMember/player-slots'){if(q.method=='PUT'){two=body;emit('/lol-lobby/v2/lobby',lobby());return J(undefined,201)}return J(two||[])}
    if(p=='/lol-game-settings/v1/game-settings')return J({HUD:{MinimapEnableAllTimers:true}});
    if(p=='/lol-champion-mastery/v1/local-player/champion-mastery')return J([{championId:86,championPoints:90000,championLevel:9}]);
    if(p=='/lol-champ-select/v1/pickable-champion-ids')return J([22,86,145,266,103,238]);
    if(p=='/lol-ranked/v1/current-ranked-stats')return J({queueMap:{RANKED_SOLO_5x5:{tier:'GOLD'}}});
    if(p=='/lol-end-of-game/v1/eog-stats-block')return phase=='EndOfGame'?J({gameId,gameMode:mode,gameLength:1830,localPlayer:{championId:champ,summonerName:'Me',detectedTeamPosition:'',items:[6692,3047,0,0,0,0,3340]},teams:[{isPlayerTeam:true,isWinningTeam:true,players:[{championId:champ}]},{isPlayerTeam:false,isWinningTeam:false,players:foes.map(c=>({championId:c,summonerName:'Someone'}))}]}):J({message:'none'},404);
    if(p=='/lol-perks/v1/inventory')return J({ownedPageCount:owned,canAddCustomPage:pages.length<owned});
    if(p=='/lol-perks/v1/pages'&&q.method=='GET')return J(pages);
    if(p=='/lol-perks/v1/pages'&&q.method=='POST'){
      if(norunes)return J({message:'Perks service down'},500);
      if(pages.length>=owned)return J({message:'Max pages reached'},400);
      body.id=nextId++;body.isDeletable=true;body.isValid=true;if(body.current)pages.forEach(x=>x.current=false);
      pages.push(body);told();return J(body);
    }
    if(p.startsWith('/lol-perks/v1/pages/')&&q.method=='PUT'){
      if(norunes)return J({message:'Perks service down'},500);
      const pg=pages.find(x=>x.id==+p.split('/').pop());
      if(!pg)return J({message:'No such page'},404);
      Object.assign(pg,body,{id:pg.id,isDeletable:pg.isDeletable,isValid:true});
      if(body.current)pages.forEach(x=>{if(x!==pg)x.current=false});
      told();return J(pg);
    }
    if(p=='/lol-perks/v1/currentpage'&&q.method=='PUT'){
      const pg=pages.find(x=>x.id===body);
      if(!pg)return J({message:'No such page'},404);
      pages.forEach(x=>x.current=x===pg);told();
      return J(undefined,201);
    }
    if(q.method=='DELETE'){pages=pages.filter(x=>x.id!=+p.split('/').pop());told();return J(undefined,204)}
    if(p=='/lol-item-sets/v1/item-sets/42/sets'){if(q.method=='PUT'){sets=body;return J(undefined,201)}return J(sets)}
    if(p.endsWith('/my-selection')){spells=[body.spell1Id,body.spell2Id];emit('/lol-champ-select/v1/session',session());return J(undefined,204)}
    J({message:'not found'},404)})});
srv.on('upgrade',(q,s)=>{if(q.headers.authorization!==AUTH)return s.destroy();
  const a=crypto.createHash('sha1').update(q.headers['sec-websocket-key']+'258EAFA5-E914-47DA-95CA-C5AB0DC85B11').digest('base64');
  s.write('HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: '+a+'\r\n\r\n');
  socks.push(s);const gone=()=>socks=socks.filter(x=>x!==s);s.on('close',gone).on('error',gone).on('data',()=>{})});
srv.listen(0,'127.0.0.1',()=>{const p=srv.address().port;fs.writeFileSync('port.txt',''+p);lock();console.log('up',p)});
