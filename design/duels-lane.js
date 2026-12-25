// The lane part of the window: one answer acted out, the others as short rows that play when pressed. lane(me, foe, width) gives the box.
const lane=(()=>{
 const TONES={answer:'#7fc4ff',wait:'#f3ca62',in:'#6fd08c',out:'#ff7b6b'},CDN='https://ddragon.leagueoflegends.com/cdn/'+DUELS.patch+'/img/',ODD={Wukong:'MonkeyKing','Nunu & Willump':'Nunu','Renata Glasc':'Renata',"Cho'Gath":'Chogath',"Kha'Zix":'Khazix',"Kai'Sa":'Kaisa',"Vel'Koz":'Velkoz',"Bel'Veth":'Belveth',LeBlanc:'Leblanc'};
 const art=c=>'https://ddragon.leagueoflegends.com/cdn/img/champion/centered/'+(ODD[c.name]??c.name.replace(/[^A-Za-z]/g,''))+'_0.jpg',spell=a=>CDN+(a.key=='P'?'passive/':'spell/')+a.icon;
 const kept=new Map,get=u=>{u=(window.PICS??{})[u]??u;if(!kept.has(u)){const i=new Image;i.src=u;kept.set(u,i)}return kept.get(u)};
 const all=new Set,seen=new WeakSet,see=new IntersectionObserver(es=>es.forEach(e=>e.isIntersecting?seen.add(e.target):seen.delete(e.target)),{rootMargin:'60px'});
 // Beside the build the words stand next to the stage and the other answers next to that; in a narrow column they go under it.
 function lane(me,foe,width,{under=width<560,h=under?Math.round(width*.29):width<700?98:106,rest=true,at}={}){
  const root=document.createElement('div'),list=answers(me,foe);let on=0,first=99,start=performance.now();root.className='lane'+(under?' under':'')+(under&&width>480?' wide':'');root.style.width=width+'px';
  const dpr=Math.max(1,window.devicePixelRatio||1),put=(tag,cls,html='')=>{const e=document.createElement(tag);e.className=cls;e.innerHTML=html;return e};
  const show=()=>{const a=list[on],more=rest&&list.length>1,wide=under?width:Math.min(Math.round(h*3.9),(more?width*.71-8:width)*(width<700?.605:.60)),k=h/PLAY.H,W=wide/k,big=put('button','big'),cv=put('canvas','');
   big.style.setProperty('--t',TONES[a.tone]);big.setAttribute('aria-label',a.head+'. '+a.say+'. Play again');cv.width=wide*dpr;cv.height=h*dpr;cv.style.cssText='width:'+wide+'px;height:'+h+'px';big.append(cv,put('div','say','<b>'+a.head+'</b>'+a.say));big.onclick=()=>start=performance.now();root.replaceChildren(big);
   if(more){const side=put('div','rest'),one=list.length==2&&!under;list.forEach((x,i)=>{if(i==on)return;const r=put('button','row'+(one?' one':''),'<div>'+[x.t,x.tool,x.tool2].filter(Boolean).map(t=>'<img alt="" src="'+get(spell(t)).src+'">').join('')+'</div><b>'+x.head+'</b>'+(one||under&&width>480?'<span>'+x.say+'</span>':''));r.style.setProperty('--t',TONES[x.tone]);r.title=x.say;r.onclick=()=>{on=i;start=performance.now();show()};side.append(r)});root.append(side)}
   see.observe(cv);root.step=now=>{if(!seen.has(cv)&&at==null&&(!window.PICS||first--<0))return;const p=at=='still'?PLAY.still(a):at??((now-start)/1000*lane.speed/PLAY.SECONDS)%1;PLAY.paint(cv.getContext('2d'),PLAY.play(a,p,W),k*dpr,w=>get(art(w=='me'?me:foe)),(w,m)=>get(spell(m)))}};
  show();all.add(root);return root}
 lane.speed=1;lane.get=get;lane.art=art;lane.spell=spell;let last=0;(function tick(t){requestAnimationFrame(tick);if(t-last<30)return;last=t;for(const r of all)r.isConnected?r.step(t):all.delete(r)})(performance.now());
 return lane})();
