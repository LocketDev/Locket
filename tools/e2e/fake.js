// A stand-in for the League client: HTTPS + websocket on 127.0.0.1, driven by GET /_do/<step>.
const https=require('https'),crypto=require('crypto'),fs=require('fs');
const PASS='secret',AUTH='Basic '+Buffer.from('riot:'+PASS).toString('base64');
let phase='None',socks=[],log=[],nextId=100;
let pages=[{id:1,name:'My own page',isDeletable:true}],sets={accountId:7,timestamp:0,itemSets:[{title:'My own set',uid:'x'}]};
let champ=0,done=false,pos='top',spells=[4,14],mode='CLASSIC',owned=3,norunes=false,foes=[],banning=false,gameId=500;
const session=()=>({localPlayerCellId:1,timer:{phase:'BAN_PICK'},bans:{myTeamBans:[],theirTeamBans:[]},theirTeam:foes.map((c,i)=>({cellId:5+i,championId:c,summonerName:'Someone '+i})),myTeam:[{cellId:1,championId:champ,assignedPosition:pos,spell1Id:spells[0],spell2Id:spells[1]}],
  actions:mode=='ARAM'?[]:[[{actorCellId:1,type:'ban',completed:!banning,championId:0}],[{actorCellId:1,type:'pick',completed:done,championId:champ}]]});
function frame(s){const b=Buffer.from(s);let h;if(b.length<126)h=Buffer.from([0x81,b.length]);else{h=Buffer.alloc(4);h[0]=0x81;h[1]=126;h.writeUInt16BE(b.length,2)}return Buffer.concat([h,b])}
const emit=(uri,data)=>socks.forEach(s=>s.write(frame(JSON.stringify([8,'x',{uri,eventType:'Update',data}]))));
const steps={
  select(q){mode=q.get('mode')||'CLASSIC';pos=q.has('pos')?q.get('pos'):'top';champ=0;foes=[];banning=q.has('ban');done=false;phase='ChampSelect';emit('/lol-gameflow/v1/gameflow-phase',phase);emit('/lol-champ-select/v1/session',session())},
  hover(q){champ=+q.get('c');emit('/lol-champ-select/v1/session',session())},
  lock(){done=true;emit('/lol-champ-select/v1/session',session())},
  foe(q){foes=q.get('c').split(',').map(Number);emit('/lol-champ-select/v1/session',session())},
  over(){phase='EndOfGame';emit('/lol-gameflow/v1/gameflow-phase',phase)},
  spam(){for(let i=0;i<50;i++)emit('/lol-champ-select/v1/session',session())},
  game(){phase='InProgress';emit('/lol-gameflow/v1/gameflow-phase',phase)},
  lobby(){phase='Lobby';emit('/lol-gameflow/v1/gameflow-phase',phase)},
  drop(q){pages=pages.filter(p=>p.id!=q.get('id'))},
  room(){owned=3}, full(){owned=1;pages=pages.filter(p=>p.id==1)}, pack(){owned=pages.length},
  edit(){const p=pages.find(x=>x.name.startsWith('Hexlite'));if(p)p.selectedPerkIds[1]=9999},
  norunes(){norunes=true}, runes(){norunes=false}, clear(){log=[]}, state(){} };
const srv=https.createServer({key:fs.readFileSync('key.pem'),cert:fs.readFileSync('cert.pem')},(q,r)=>{
  let b='';q.on('data',d=>b+=d).on('end',()=>{
    const u=new URL(q.url,'https://x'),J=(o,c=200)=>{r.writeHead(c,{'content-type':'application/json'});r.end(o===undefined?'':JSON.stringify(o))};
    if(u.pathname.startsWith('/_do/')){steps[u.pathname.slice(5)](u.searchParams);return J({phase,champ,pages,sets,spells,clients:socks.length,log})}
    // Riot's in-game API, which has no password: top lane, killed early by the laner.
    if(u.pathname=='/liveclientdata/allgamedata'){if(phase!='InProgress')return J({message:'no game'},404);
      const P=(name,c,team,position)=>({riotId:name+'#1',riotIdGameName:name,summonerName:name+'#1',rawChampionName:'game_character_displayname_'+c,team,position,isDead:false,items:[]});
      return J({activePlayer:{riotId:'Me#1',summonerName:'Me#1',currentGold:500,level:3},allPlayers:[P('Me','Aatrox','ORDER','TOP'),P('Someone','Darius','CHAOS','TOP')],
        events:{Events:[{EventName:'ChampionKill',EventTime:200,KillerName:'Someone',VictimName:'Me'}]},gameData:{gameTime:300}})}
    if(q.headers.authorization!==AUTH)return J({message:'no auth'},403);
    log.push(q.method+' '+u.pathname);const body=b?JSON.parse(b):null,p=u.pathname;
    if(p=='/lol-gameflow/v1/gameflow-phase')return J(phase);
    if(p=='/lol-gameflow/v1/session')return J({gameData:{queue:{gameMode:mode,mapId:mode=='ARAM'?12:11}}});
    if(p=='/lol-champ-select/v1/session')return phase=='ChampSelect'?J(session()):J({message:'No active delegate'},404);
    if(p=='/lol-summoner/v1/current-summoner')return J({summonerId:42});
    if(p=='/lol-champion-mastery/v1/local-player/champion-mastery')return J([{championId:86,championPoints:90000}]);
    if(p=='/lol-champ-select/v1/pickable-champion-ids')return J([22,86,145,266,103,238]);
    if(p=='/lol-ranked/v1/current-ranked-stats')return J({queueMap:{RANKED_SOLO_5x5:{tier:'GOLD'}}});
    if(p=='/lol-end-of-game/v1/eog-stats-block')return phase=='EndOfGame'?J({gameId,gameMode:mode,localPlayer:{championId:champ,summonerName:'Me',detectedTeamPosition:''},teams:[{isPlayerTeam:true,isWinningTeam:true,players:[{championId:champ}]},{isPlayerTeam:false,isWinningTeam:false,players:foes.map(c=>({championId:c,summonerName:'Someone'}))}]}):J({message:'none'},404);
    if(p=='/lol-perks/v1/inventory')return J({ownedPageCount:owned,canAddCustomPage:pages.length<owned});
    if(p=='/lol-perks/v1/pages'&&q.method=='GET')return J(pages);
    if(p=='/lol-perks/v1/pages'&&q.method=='POST'){
      if(norunes)return J({message:'Perks service down'},500);
      if(pages.length>=owned)return J({message:'Max pages reached'},400);
      body.id=nextId++;body.isDeletable=true;body.isValid=true;if(body.current)pages.forEach(x=>x.current=false);
      pages.push(body);return J(body);
    }
    if(p.startsWith('/lol-perks/v1/pages/')&&q.method=='PUT'){
      if(norunes)return J({message:'Perks service down'},500);
      const pg=pages.find(x=>x.id==+p.split('/').pop());
      if(!pg)return J({message:'No such page'},404);
      Object.assign(pg,body,{id:pg.id,isDeletable:pg.isDeletable,isValid:true});
      if(body.current)pages.forEach(x=>{if(x!==pg)x.current=false});
      return J(pg);
    }
    if(p=='/lol-perks/v1/currentpage'&&q.method=='PUT'){
      const pg=pages.find(x=>x.id===body);
      if(!pg)return J({message:'No such page'},404);
      pages.forEach(x=>x.current=x===pg);
      return J(undefined,201);
    }
    if(q.method=='DELETE'){pages=pages.filter(x=>x.id!=+p.split('/').pop());return J(undefined,204)}
    if(p=='/lol-item-sets/v1/item-sets/42/sets'){if(q.method=='PUT'){sets=body;return J(undefined,201)}return J(sets)}
    if(p.endsWith('/my-selection')){spells=[body.spell1Id,body.spell2Id];emit('/lol-champ-select/v1/session',session());return J(undefined,204)}
    J({message:'not found'},404)})});
srv.on('upgrade',(q,s)=>{if(q.headers.authorization!==AUTH)return s.destroy();
  const a=crypto.createHash('sha1').update(q.headers['sec-websocket-key']+'258EAFA5-E914-47DA-95CA-C5AB0DC85B11').digest('base64');
  s.write('HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: '+a+'\r\n\r\n');
  socks.push(s);const gone=()=>socks=socks.filter(x=>x!==s);s.on('close',gone).on('error',gone).on('data',()=>{})});
srv.listen(0,'127.0.0.1',()=>{const p=srv.address().port;fs.writeFileSync('port.txt',''+p);fs.writeFileSync('League/lockfile',`LeagueClient:1:${p}:${PASS}:https`);console.log('up',p)});
