// The top of the window as the lane itself: the two portraits act out the answer, and abilities cross between them.
// scene(me, foe, {w, h, zoom}) gives the element. What happens comes from duels-play.js; this only decides how it looks.
const scene=(()=>{
 const OVER=.30; // How much more art there is outside the window, for when somebody leans in.
 const {art,spell,get}=lane,cl=x=>Math.max(0,Math.min(1,x)),UP='#6fd08c',DOWN='#ff7b6b';
 const cache=new Map,sheet=(w,h)=>{const c=document.createElement('canvas');c.width=Math.ceil(w);c.height=Math.ceil(h);return c},ok=i=>i.complete&&i.naturalWidth;
 // Riot's splash, running out into the page towards the middle and the bottom.
 function portrait(c,aw,h,left,grey){const w=aw*(1+OVER),off=aw*OVER;const im=get(art(c)),id=[c.name,w|0,h|0,left,grey].join();if(!ok(im))return null;if(cache.has(id))return cache.get(id);
  const cv=sheet(w,h),g=cv.getContext('2d'),k=Math.max(w/im.naturalWidth,h/im.naturalHeight),iw=im.naturalWidth*k,ih=im.naturalHeight*k;g.imageSmoothingQuality='high';if(grey)g.filter='grayscale(1) brightness(.75)';const mid=(left?off:0)+aw*.5,x=Math.min(0,Math.max(w-iw,mid-iw/2));g.drawImage(im,x,(h-ih)*.3,iw,ih);g.filter='none';g.globalCompositeOperation='destination-in';
  const fade=(x0,y0,x1,y1,...st)=>{const l=g.createLinearGradient(x0,y0,x1,y1);st.forEach(([o,a])=>l.addColorStop(o,'rgba(0,0,0,'+a+')'));g.fillStyle=l;g.fillRect(0,0,w,h)};
  left?fade(off,0,w,0,[0,1],[.42,1],[.72,.5],[1,0]):fade(aw,0,0,0,[0,1],[.42,1],[.72,.5],[1,0]);fade(0,0,0,h,[0,1],[.45,1],[.80,.28],[1,.06]);cache.set(id,cv);return cv}
 // An ability without its frame: the picture fades out at the rim, so it reads as the ability and not as a button.
 function light(a,z,grey){const im=get(spell(a)),id=[a.icon,z|0,grey].join();if(!ok(im))return null;if(cache.has(id))return cache.get(id);
  const cv=sheet(z,z),g=cv.getContext('2d'),c=im.naturalWidth*.05;g.imageSmoothingQuality='high';if(grey)g.filter='grayscale(1)';g.drawImage(im,c,c,im.naturalWidth-2*c,im.naturalWidth-2*c,0,0,z,z);g.filter='none';g.globalCompositeOperation='destination-in';const r=g.createRadialGradient(z/2,z/2,z*.33,z/2,z/2,z*.51);r.addColorStop(0,'#000');r.addColorStop(1,'#0000');g.fillStyle=r;g.fillRect(0,0,z,z);cache.set(id,cv);return cv}
 // Stands in for the app's own curve.
 const CURVE=[[0,.70],[.06,.70],[.11,.80],[.15,.96],[.19,.94],[.24,.84],[.38,.60],[.43,.44],[.47,.22],[.54,.17],[.62,.18],[.74,.12],[.86,.04],[.94,.02],[1,.03]];
 function curve(w,h){const mid=.46,pt=([x,y])=>(x*w).toFixed(1)+','+(y*h).toFixed(1),i=7,t=(mid-CURVE[i-1][1])/(CURVE[i][1]-CURVE[i-1][1]),cut=[CURVE[i-1][0]+(CURVE[i][0]-CURVE[i-1][0])*t,mid],a=[...CURVE.slice(0,i),cut],b=[cut,...CURVE.slice(i)],
  side=(pts,c,n)=>`<path d="M${pt([pts[0][0],mid])} L${pts.map(pt).join(' L')} L${pt([pts.at(-1)[0],mid])}Z" fill="url(#c${n})"/><polyline points="${pts.map(pt).join(' ')}" fill="none" stroke="${c}" stroke-width="2.6" stroke-linejoin="round"/>`,
  chip=(x,y,t)=>`<circle cx="${x*w}" cy="${y*h}" r="9.5" fill="#dfe2e5"/><text x="${x*w}" y="${y*h+4}" text-anchor="middle" font-size="11.5" font-weight="600" fill="#141517">${t}</text>`;
  return`<svg width="${w}" height="${h+16}"><defs><linearGradient id="cu" x2="0" y2="1"><stop stop-color="${UP}" stop-opacity=".7"/><stop offset="1" stop-color="${UP}" stop-opacity=".18"/></linearGradient><linearGradient id="cd" x2="0" y2="1"><stop stop-color="${DOWN}" stop-opacity=".18"/><stop offset="1" stop-color="${DOWN}" stop-opacity=".7"/></linearGradient></defs>${side(a,DOWN,'d')}${side(b,UP,'u')}<line x1="0" x2="${w}" y1="${mid*h}" y2="${mid*h}" stroke="#fff" stroke-opacity=".35"/>${chip(.294,.75,6)}${chip(.47,.22,9)}${[[0,'Level 1','start'],[.294,'6','middle'],[.588,'11','middle'],[.88,'16','middle'],[1,'18','middle']].map(([x,t,k])=>`<text x="${x*w}" y="${h+13}" text-anchor="${k}" font-size="11" fill="#9aa0a6">${t}</text>`).join('')}</svg>`}

 const all=new Set;
 function scene(me,foe,{w=640,h=296,zoom=1,at,curve:withCurve=true,place='You',say=['Play safe until level 9','Even lane','51.1% of 4,119 games']}={}){
  const root=document.createElement('div'),list=answers(me,foe),dpr=zoom*(window.devicePixelRatio||1),roomy=w>=760;let on=0,start=performance.now();
  root.className='scene'+(roomy?' roomy':'');root.style.cssText=`--w:${w};--h:${h};zoom:${zoom}`;
  const aw=w*(w>1000?.34:.37),band=withCurve?h*.625:h*.42,cw=w-2*aw*.86,ch=h-(roomy?232:222);
  root.innerHTML=`<canvas></canvas>${withCurve?`<div style="position:absolute;left:${aw*.86}px;top:${roomy?66:60}px">${(typeof withCurve=='function'?withCurve:curve)(cw,ch)}</div><div class="top"><b>${say[0]}</b><span><i>${say[1]}</i>${say[2]}</span></div>`:''}<canvas></canvas><div class="who me"><b>${me.name}</b><small>${place}</small></div><div class="who foe"><b>${foe.name}</b><small>In your lane</small></div><div class="do"></div>`;
  const glow=sheet(1,1),[back,front]=root.querySelectorAll('canvas'),words=root.querySelector('.do');for(const c of[back,front]){c.width=Math.round(w*dpr);c.height=Math.round(h*dpr)}
  const tone=a=>a.tone=='in'||a.tone=='out'?a.tone:'';
  const show=()=>{const a=list[on];words.innerHTML=`<button class="now" aria-label="${a.head}. ${a.say}. Play again"><b class="${tone(a)}">${a.head}</b><span>${a.say}</span></button><div class="also"></div>`;words.firstChild.onclick=()=>start=performance.now();
   list.forEach((x,i)=>{if(i==on)return;const b=document.createElement('button');b.title=x.say;b.innerHTML=`<img alt="" src="${get(spell(x.t)).src}"><span class="${tone(x)}">${x.head}</span>`;b.onclick=()=>{on=i;start=performance.now();show()};words.lastChild.append(b)})};
  // Units of the play are `k` pixels; the players stand where the portraits are strongest.
  const k=(roomy?1.62:1.42),edge=aw*.44/k,W=w/k,Y=63,X=x=>x*k,yy=y=>band+(y-Y)*k*(y>Y?.22:.72);
  function draw(p){const m=PLAY.play(list[on],p,W,edge),g=back.getContext('2d'),f=front.getContext('2d');for(const c of[g,f]){c.setTransform(1,0,0,1,0,0);c.clearRect(0,0,back.width,back.height);c.setTransform(dpr,0,0,dpr,0,0);c.globalAlpha=1}
   const person=(q,extra=1)=>{const mine=q.who=='me',home=mine?edge:W-edge,im=portrait(mine?me:foe,aw*dpr,h*dpr,mine,!!q.grey);if(!im)return;let dx=(q.x-home)*k;dx=Math.sign(dx)*Math.min(Math.abs(dx)*.36,aw*(OVER-.03));const s=(q.s??1)*(1+Math.min(.05,Math.abs(dx)/aw*.10)),dy=(q.y-Y)*k*.30;
     g.save();g.globalAlpha=cl((q.a??1)*(q.dim?.55:1)*extra);g.translate((mine?aw*.4:w-aw*.4)+dx,h*.42+dy);if(q.rot)g.rotate(q.rot*.35*(mine?-1:1));g.scale(s,s);if(q.flash)g.filter=`brightness(${1+.9*q.flash})`;g.drawImage(im,mine?-aw*(.4+OVER):-aw*.6,-h*.42,aw*(1+OVER),h);g.restore()};
   const bloom=(c,x,y,r,a,col='255,255,255')=>{if(a<=0)return;const l=c.createRadialGradient(x,y,0,x,y,r);l.addColorStop(0,`rgba(${col},${a})`);l.addColorStop(.35,`rgba(${col},${a*.35})`);l.addColorStop(1,`rgba(${col},0)`);c.globalAlpha=1;c.fillStyle=l;c.fillRect(x-r,y-r,2*r,2*r)};
   const ability=(q,x,y,z,a)=>{const im=light(q,Math.round(z*dpr),q.grey);if(!im||z<3)return;f.save();f.globalAlpha=cl(a);f.translate(x,y);if(q.rot)f.rotate(q.rot);if(q.half){f.beginPath();f.rect(q.half>0?0:-z,-z,z,2*z);f.clip()}f.drawImage(im,-z/2,-z/2,z,z);f.globalCompositeOperation='lighter';f.globalAlpha=cl(a)*.35;f.drawImage(im,-z/2,-z/2,z,z);f.restore()};
   const badge=(key,x,y,b)=>{if(key=='P')return;f.globalAlpha=1;f.fillStyle='#e6e8ea';f.beginPath();f.roundRect(x-b/2,y-b/2,b,b,b*.24);f.fill();f.fillStyle='#141517';f.font=`600 ${b*.76}px App,Barlow,sans-serif`;f.textAlign='center';f.textBaseline='middle';f.fillText(key,x,y+b*.05)};
   // Their reach is red light from their side of the page; yours is white.
   const cards=m.filter(q=>q.k=='card');for(const q of cards)person(q,q.bare?.8:1);
   if(m.some(q=>q.k=='spot'))person({who:'me',x:edge,y:Y,a:m.find(q=>q.k=='spot').a*.6});
   for(const q of m)if(q.k=='zone'){const red=q.c==DOWN,out=q.x1>=W-1||q.x0>1&&red,x0=X(q.x0),x1=X(q.x1),col=red?'255,96,80':'236,238,240',c=(glow.width!=back.width&&(glow.width=back.width,glow.height=back.height),glow.getContext('2d')),A=red?.42:.26,ramp=14/(x1-x0),l=c.createLinearGradient(x0,0,x1,0);
     c.setTransform(1,0,0,1,0,0);c.globalCompositeOperation='source-over';c.clearRect(0,0,glow.width,glow.height);c.setTransform(dpr,0,0,dpr,0,0);const st=q.x0<=1?[[0,.1],[.6,.35],[1-ramp,1],[1,0]]:q.x1>=W-1?[[0,0],[ramp,1],[.4,.35],[1,.1]]:[[0,0],[ramp,1],[.5,.45],[1-ramp,1],[1,0]];for(const[o,v]of st)l.addColorStop(o,`rgba(${col},${A*v})`);c.fillStyle=l;c.fillRect(x0,0,x1-x0,h);
     c.globalCompositeOperation='destination-in';const v=c.createLinearGradient(0,band-h*.36,0,band+h*.34);for(const[o,t]of[[0,0],[.2,.12],[.5,1],[.62,.9],[.85,.12],[1,0]])v.addColorStop(o,`rgba(0,0,0,${t})`);c.fillStyle=v;c.fillRect(0,0,w,h);g.globalAlpha=q.a;g.drawImage(glow,0,0,w,h);g.globalAlpha=1}
   const plate=c=>c=='me'?(roomy?28:16):w-(roomy?28:16),base=h-9;
   for(const q of m){
    if(q.k=='ring'){const t=1-q.a;bloom(f,X(q.x),yy(q.y),(34+40*t)*k*.8,.75*q.a)}
    else if(q.k=='dart'){f.save();f.globalAlpha=cl(q.a??1);f.translate(X(q.x),yy(q.y));if(q.rot)f.rotate(q.rot);const l=f.createLinearGradient(-46,0,14,0);l.addColorStop(0,'#fff0');l.addColorStop(1,'#fff');f.fillStyle=l;f.beginPath();f.moveTo(-46,0);f.quadraticCurveTo(0,-4,14,0);f.quadraticCurveTo(0,4,-46,0);f.fill();f.restore()}
    else if(q.k=='tile'&&!q.dock){const x=X(q.x),y=yy(q.y),z=q.z*k*(q.tiny?1.15:1.12);if(!q.bare)bloom(f,x,y,z*.95,.16*(q.a??1));ability(q,x,y,z,q.a??1);if(!q.bare&&q.z>26)badge(q.key,x+z*.34,y+z*.34,17)}
    else if(q.k=='tile'){// What each side still has, over the name. While theirs is on, it's on them.
     const mine=q.who=='me',z=30,x=plate(q.who)+(mine?1:-1)*(z/2+(q.dock==2?38:0)),y=base-(roomy?68:62);
     if(q.on){const c=cards.find(b=>b.who==q.who&&!b.bare),left=q.run==null||!q.run?1:1-q.run*.45,pulse=1+.04*Math.sin(p*60);ability({...q,grey:false},X(mine?edge+6:W-edge-6)+((c?.x??0)-(mine?edge:W-edge))*k*.36,band,62*pulse*(roomy?1.15:1),.88*left)}
     f.save();f.globalAlpha=q.secs||q.grey?.75:q.held?.5:1;const im=get(spell(q));f.beginPath();f.roundRect(x-z/2,y-z/2,z,z,5);f.clip();if(q.grey)f.filter='grayscale(1) brightness(.85)';if(ok(im))f.drawImage(im,x-z/2,y-z/2,z,z);f.filter='none';if(q.fill!=null){f.globalAlpha=.72;f.fillStyle='#07080a';f.fillRect(x-z/2,y-z/2,z,z*(1-q.fill))}f.restore();f.globalAlpha=1;
     if(q.secs){f.fillStyle='#fff';f.font=`600 ${z*.52}px App,Barlow,sans-serif`;f.textAlign='center';f.textBaseline='middle';f.fillText(q.secs,x,y+1)}else if(q.held){f.fillStyle='#fff';f.fillRect(x-6,y-7,4,14);f.fillRect(x+2,y-7,4,14)}else badge(q.key,x+z*.36,y+z*.36,14)}
    else if(q.k=='card'&&!q.bare){const mine=q.who=='me',bw=roomy?132:106,x=plate(q.who)-(mine?0:bw),y=base+2;f.globalAlpha=1;f.fillStyle='#ffffff22';f.beginPath();f.roundRect(x,y,bw,4,2);f.fill();const part=(v,c)=>{f.fillStyle=c;f.beginPath();f.roundRect(mine?x:x+bw*(1-v),y,bw*v,4,2);f.fill()};part(q.lag,'#fff');part(q.hp,mine?UP:DOWN)}
    else if(q.k=='cast'){const bw=roomy?56:44,x=plate('foe')-bw,y=base-(roomy?91:85);f.globalAlpha=1;f.fillStyle='#fff';f.beginPath();f.roundRect(x+bw*(1-q.full),y,bw*q.full,3,1.5);f.fill()}}
  }
  show();root.draw=draw;root.pick=i=>{on=i;start=performance.now();show()};const calm=matchMedia('(prefers-reduced-motion: reduce)').matches;
  root.step=now=>draw(at=='still'||calm?PLAY.still(list[on]):at??((now-start)/1000*(scene.speed??1)/PLAY.SECONDS)%1);all.add(root);return root}
 let last=0;(function tick(t){requestAnimationFrame(tick);if(t-last<30)return;last=t;for(const r of all)r.isConnected?r.step(t):all.delete(r)})(performance.now());
 return scene})();
