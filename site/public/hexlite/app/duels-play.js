// The matchup answers acted out with Riot's own pictures: champion cards (cut from the splash the app already has) are the players,
// ability icons are the abilities.
// play(a, p, W) gives what to draw for answer `a` at `p` of the loop on a stage W wide and H high; paint() draws it.
// Nothing here is a drawing of an ability: pictures move, turn grey, break or bounce, and life bars drop. Needs duels.js.
const PLAY=(()=>{
 const H=116,Y=63,C=56,CH=74,D=28,BIG=40,EDGE=47,SECONDS=4.4;
 const INK='#eceef0',MINE='#7fc4ff',HOLD='#f3ca62',UP='#6fd08c',DOWN='#ff7b6b';
 const cl=x=>Math.max(0,Math.min(1,x)),mix=(a,b,t)=>a+(b-a)*t,ease=t=>t*t*(3-2*t),out=t=>1-(1-t)**3,quick=t=>t*t;
 const span=(p,a,b)=>p<a||p>=b?null:(p-a)/(b-a);
 // [time, value] points with a soft start and end between them.
 const keys=(p,...k)=>{if(p<=k[0][0])return k[0][1];for(let i=1;i<k.length;i++)if(p<=k[i][0])return mix(k[i-1][1],k[i][1],ease((p-k[i-1][0])/(k[i][0]-k[i-1][0]||1)));return k.at(-1)[1]};
 const HOME=.90,BACK=.985;                                                                         // The last tenth goes back to the start.
 const LOBS=new Set('circle spikes cage lob bounce star rain mines keg'.split(' ')),FLIES=new Set('orb heart bolt spear arrow blade roll wave tornado volley pair hook lash scythe beam cone boomerang'.split(' '));

 // One frame. Scenes move the two cards and say when somebody is hit; the rest follows from that.
 function stage(o,p,W,edge){
  const L=edge,R=W-edge,s={p,W,L,R,me:{x:L,y:Y},foe:{x:R,y:Y},hits:[],hurts:[],under:[],fx:[],their:{},my:{},my2:{}};
  const tile=(who,ab,x,y,z,o)=>({k:'tile',who,key:ab.key,icon:ab.icon,x,y,z,a:1,...o});
  const T=o.t,far=o.far,near=t=>!FLIES.has(t.shape)&&!LOBS.has(t.shape);
  s.T=T;s.far=far;s.near=near;s.tile=tile;
  // An ability in the air from x0 to x1. Echoes of the icon behind it show where it came from.
  s.fly=(who,ab,x0,x1,a,b,{lob=LOBS.has(ab.shape??T.scene.split(' ')[1]),y0=Y,y1=Y,edge=who=='foe'?DOWN:MINE,z=BIG}={})=>{
   const at=t=>[mix(x0,x1,lob?t:mix(t,quick(t),.35)),mix(y0,y1,t)-(lob?30*Math.sin(t*Math.PI):0)];
   for(const[lag,al]of[[.075,.12],[.05,.22],[.025,.38],[0,1]]){const t=span(p-lag,a,b);if(t==null||p>=b)continue;const[x,y]=at(t);s.fx.push(tile(who,ab,x,y,z*mix(.6,1,cl(t*5)),{a:al,edge:lag?0:edge,bare:!!lag}))}};
  // It's stopped: the picture breaks in two and falls.
  s.crack=(who,ab,x,y,at,z=BIG)=>{const t=span(p,at,at+.16);if(t==null)return;for(const d of[-1,1])s.fx.push(tile(who,ab,x+d*(2+13*out(t)),y-7*Math.sin(t*3)+30*t*t,z,{half:d,rot:d*.75*t,a:1-t*t,bare:true}))};
  // It goes through or lands: an outline that opens up.
  s.pop=(x,y,at,c,z=BIG,grow=26)=>{const t=span(p,at,at+.11);if(t!=null)s.fx.push({k:'ring',x,y,z:z+grow*out(t),a:1-t,c,w:3.2*(1-t)+.6})};
  // Yours held out in front of you, from a to b, taking a knock at `hit`.
  s.guard=(ab,x,a,b,hit,who='me')=>{const g=keys(p,[a,0],[a+.045,1.18],[a+.07,1],[b,1],[b+.05,0]);if(g>0.02){const t=hit!=null?span(p,hit,hit+.10):null,d=who=='me'?-1:1;s.fx.push(tile(who,ab,x+(t!=null?d*9*Math.sin(t*Math.PI):0),Y,(BIG+6)*g,{edge:who=='me'?MINE:DOWN,a:cl(g*1.5)}))}};
  // Hitting them: up close with a lunge, or from where you stand. Sets where you are from `t` on.
  s.strike=(t,x=R,from=s.me.x,n=2,every=.115)=>{
   for(let i=0;i<n;i++)s.hits.push(t+i*every);
   if(far){for(let i=0;i<n;i++){const q=span(p,t+i*every-.07,t+i*every);if(q!=null)s.fx.push({k:'dart',x:mix(from+30,x-26,q),y:Y})}return}
   if(p<t-.10||p>BACK)return;const by=x-C-1;
   s.me.x=keys(p,[t-.10,from],[t,by],...Array.from({length:n-1},(_,i)=>[[t+i*every+every*.55,by-15],[t+(i+1)*every,by]]).flat(),[HOME,by-6],[BACK,L]);s.me.y=keys(p,[t-.10,s.me.y],[t,Y])};
  // Using yours on somebody at x, landing at e. By hand you go there with it.
  s.use=(ab,a,e,x=R,{from=L,stun=true}={})=>{
   if(near(ab)){if(p>=a){s.me.x=keys(p,[a,from],[e,x-C-1],[HOME,x-C-6],[BACK,L]);const t=span(p,a,e+.05);if(t!=null)s.fx.push(tile('me',ab,s.me.x+30,Y,BIG*mix(.7,1,cl(t*4)),{edge:MINE}))}}
   else s.fly('me',ab,from+20,x-14,a,e);
   s.pop(x-16,Y,e,MINE);s.hits.push(e);if(stun)s.stun(e+.01,.86)};
  s.stun=(a,b)=>{if(p>=a&&p<b){s.foe.grey=1;s.foe.rot=.10*cl((p-a)*40)*cl((b-p)*30);}};
  // They cross the lane with their ability in front of them.
  s.rush=(to,a,b,{back=HOME,leap=true}={})=>{const k=T.scene.split(' ')[1],t=span(p,a,b),blink=k=='blink';
   if(blink){s.foe.x=p<(a+b)/2?R:mix(to,R,ease(cl((p-back)/(BACK-back))));if(t!=null)s.foe.a=Math.abs(1-2*t)}
   else{s.foe.x=p<b?mix(R,to,quick(cl((p-a)/(b-a)))):mix(to,R,ease(cl((p-back)/(BACK-back))));if(t!=null){if(k=='leap')s.foe.y=Y-18*Math.sin(t*Math.PI);for(const[lag,al]of[[.03,.28],[.06,.14]]){const u=cl((p-lag-a)/(b-a));s.under.push({k:'card',who:'foe',x:mix(R,to,quick(u)),y:s.foe.y,a:al,bare:true})}}}
   if(p>=a-.05&&p<b+.03)s.fx.push(tile('foe',T,s.foe.x-(blink?0:28),s.foe.y,BIG*cl((p-a+.05)*18),{edge:DOWN,a:s.foe.a??1}));s.their.used=b};
  return s}

 const sidestep=(s,from=.10,to=.42)=>{const{p,L}=s;s.me.y=keys(p,[from,Y],[from+.09,Y-22],[to-.08,Y-22],[to,Y]);s.me.s=1-(Y-s.me.y)/22*.20;s.me.x=L+keys(p,[from,0],[from+.09,30],[to,30],[.5,12],[HOME,12],[BACK,0]);const g=keys(p,[from,0],[from+.06,.30],[to-.04,.30],[to,0]);if(g>0)s.under.push({k:'spot',x:L,y:Y+6,a:g})};
 const miss=(s,a=.10,b=.36)=>{s.fly('foe',s.T,s.R-20,LOBS.has(s.T.scene.split(' ')[1])?s.L:-24,a,b,{y1:Y+31});if(LOBS.has(s.T.scene.split(' ')[1]))s.pop(s.L,Y+22,b,DOWN);s.their.used=a+.02};
 const incoming=(s,to,a=.09,b=.29)=>{s.fly('foe',s.T,s.R-20,to,a,b);s.their.used=a+.02};
 const cc=o=>o.t.is.includes('cc'),dashes=o=>o.t.is.includes('dash');
 const block=(s,o)=>{const x=s.L+48;if(dashes(o)){s.rush(s.L+94,.12,.27);s.guard(o.tool,x,.05,.36,.27);s.pop(x+10,Y,.27,MINE);s.my.used=.27;if(s.p>=.27)s.foe.x=keys(s.p,[.27,s.L+94],[.33,s.L+118],[HOME,s.L+118],[BACK,s.R]);s.strike(.52,s.L+118);return}
  incoming(s,x+32);s.guard(o.tool,x,.05,.36,.29);s.crack('foe',s.T,x+34,Y,.29);s.pop(x,Y,.29,MINE,BIG+6);s.my.used=.36;s.strike(.60)};
 // Theirs is up on them, and runs out at `end`.
 const up=(s,end,from=-1)=>{s.their.up=[from,end];s.their.used=end};
 const F={
  wall:block,brace:block,shield:block,
  parry(s,o){const x=s.L+48,to=dashes(o)?s.L+116:s.R;if(dashes(o)){s.rush(to,.12,.27)}else{incoming(s,x+32);s.crack('foe',s.T,x+34,Y,.29)}
   s.guard(o.tool,x,.05,.31,.28);s.pop(x+6,Y,.28,INK,BIG+6,40);s.fly('me',o.tool,x,to-16,.33,.42,{lob:false,z:BIG+4});s.pop(to-14,Y,.42,MINE);s.my.used=.31;s.hits.push(.42);if(cc(o))s.stun(.42,.88);s.strike(.62,to)},
  hop(s,o){const d=dashes(o),to=s.L+100;if(d)s.rush(to,.14,.30);else{s.fly('foe',s.T,s.R-20,-24,.10,.38);s.their.used=.12}
   const g=keys(s.p,[.06,0],[.13,1],[.37,1],[.45,0]);s.me.a=1-.78*g;if(g>.02)s.over=[s.tile('me',o.tool,s.L,Y-14*g,BIG*mix(.5,1,g),{edge:MINE,a:g})];s.my.used=.42;s.pop(s.L,Y,.43,MINE,C);s.strike(.60,d?to:s.R)},
  free(s,o){const d=dashes(o),to=s.L+112,x=s.L+34;if(d)s.rush(to,.14,.30);else{incoming(s,x+20,.09,.29);const t=span(s.p,.29,.45);if(t!=null)s.fx.push(s.tile('foe',s.T,x+20+34*t,Y-46*t+90*t*t,BIG*(1-.3*t),{rot:2.4*t,a:1-t*t,bare:true}))}
   if(s.p>.05&&s.p<.52){s.me.edge=MINE;s.my.up=[.05,.52]}s.my.used=.52;s.pop(s.L,Y,.29,MINE,C);s.strike(.58,d?to:s.R)},
  dash(s,o){const{p,L}=s,x1=L+66;s.fly('foe',s.T,s.R-20,LOBS.has(s.T.scene.split(' ')[1])?L:-24,.08,.38,{y1:Y+31});s.their.used=.10;
   s.me.x=keys(p,[.12,L],[.22,x1],[HOME,x1],[BACK,L]);s.me.y=keys(p,[.12,Y],[.20,Y-22],[.32,Y-22],[.40,Y]);s.me.s=1-(Y-s.me.y)/22*.20;const g=keys(p,[.12,0],[.18,.34],[.36,.34],[.42,0]);if(g>0)s.under.push({k:'spot',x:L,y:Y+6,a:g});
   const t=span(p,.10,.26);if(t!=null)s.fx.push(s.tile('me',o.tool,s.me.x+30,s.me.y,BIG*.85*cl(t*5)*cl((1-t)*5),{edge:MINE}));s.my.used=.24;s.strike(.58,s.R,x1)},
  after(s,o){sidestep(s);miss(s);s.my.used=.46;s.use(o.tool,.46,.57,s.R,{from:s.me.x});s.strike(.70,s.R,s.near(o.tool)?s.R-C-1:s.L+12)},
  field(s,o){const x=s.L+104;s.zone=[0,x-C/2+4,MINE,keys(s.p,[.02,0],[.08,1],[.80,1],[.90,0])];s.guard(o.tool,s.L+44,.04,.40);s.rush(x+4,.16,.27);s.crack('foe',s.T,x-20,Y,.28);s.pop(x-24,Y,.27,MINE);if(s.p>=.27)s.foe.x=keys(s.p,[.27,x+4],[.34,x+26],[HOME,x+26],[BACK,s.R]);s.my.used=.42;s.stun(.27,.44);s.strike(.52,x+26)},
  stop(s,o){const m=mix(s.L,s.R,.62);s.rush(m,.14,.27);s.fly('me',o.tool,s.L+20,m-22,.17,.27,{lob:false});s.pop(m-20,Y,.27,MINE);s.crack('foe',s.T,m-26,Y,.27);s.hits.push(.27);if(s.p>=.27)s.foe.x=keys(s.p,[.27,m],[.36,s.R]);s.my.used=.17;s.stun(.27,.50);s.strike(.60)},
  push(s,o){const m=s.L+74;s.rush(m,.12,.24);s.hurts.push(.24);const n=s.near(o.tool);if(n){const t=span(s.p,.30,.42);if(t!=null)s.fx.push(s.tile('me',o.tool,s.L+34,Y,BIG*cl(t*6),{edge:MINE}))}else s.fly('me',o.tool,s.L+10,m-18,.30,.37,{lob:false});
   s.pop(m-16,Y,.38,MINE,BIG,40);s.hits.push(.38);if(s.p>=.38)s.foe.x=keys(s.p,[.38,m],[.47,s.R]);s.my.used=.36;s.stun(.38,.52);if(s.far)s.strike(.64)},
  land(s,o){const m=mix(s.L,s.R,.60);s.rush(m,.12,.25);s.my.used=.32;s.use(o.tool,.32,.42,m);s.strike(.58,m,s.near(o.tool)?m-C-1:s.L)},
  retreat(s,o){const x0=s.L+48,m=s.L+116;s.me.x=keys(s.p,[.30,x0],[.39,s.L],[HOME,s.L],[BACK,x0]);s.rush(m,.12,.25);const t=span(s.p,.27,.42);if(t!=null)s.fx.push(s.tile('me',o.tool,s.me.x-24,Y,BIG*.85*cl(t*5)*cl((1-t)*5),{edge:MINE}));s.my.used=.38;s.strike(.56,m,s.L,3)},
  keep(s,o){const{p}=s,k=s.T.scene.split(' ')[1],m=k=='clone'?s.R:s.R-46;s.my.held=.44;s.foe.x=keys(p,[.14,m],[.26,s.R],[HOME,s.R],[BACK,m]);if(k=='blink'){s.foe.x=p<.20||p>BACK?m:mix(s.R,m,ease(cl((p-HOME)/(BACK-HOME))));const t=span(p,.14,.26);if(t!=null)s.foe.a=Math.abs(1-2*t)}
   if(k=='clone'){const g=keys(p,[.14,0],[.24,1],[HOME,1],[BACK,0]);if(g>0)s.under.push({k:'card',who:'foe',x:s.R-64*g,y:Y,a:.35*g,bare:true})}
   const t=span(p,.10,.30);if(t!=null)s.fx.push(s.tile('foe',s.T,s.foe.x-24,Y,BIG*cl(t*5)*cl((1-t)*4),{edge:DOWN}));s.their.used=.26;s.my.used=.46;s.use(o.tool,.46,.57);s.strike(.70,s.R,s.near(o.tool)?s.R-C-1:s.L)},
  hold(s,o){up(s,.40);if(s.T.is.includes('gone'))s.foe.a=1-.72*keys(s.p,[0,1],[.38,1],[.43,0],[.93,0],[1,1]);s.my.held=.44;s.my.used=.46;s.use(o.tool,.46,.57);s.strike(.70,s.R,s.near(o.tool)?s.R-C-1:s.L)},
  bait(s,o){const x=s.R-50;s.my2.held=.48;s.fly('me',o.tool,s.L+20,x-34,.10,.25,{lob:false});s.my.used=.12;s.guard(s.T,x,.13,.40,.25,'foe');s.their.used=.42;s.crack('me',o.tool,x-34,Y,.25);s.pop(x,Y,.25,DOWN,BIG+6);s.my2.used=.50;s.use(o.tool2,.50,.61);s.strike(.73,s.R,s.near(o.tool2)?s.R-C-1:s.L)},
  pop(s,o){up(s,.26);s.my2.held=.42;if(s.near(o.tool)){s.me.x=keys(s.p,[.10,s.L],[.24,s.R-C-1],[.36,s.L]);const t=span(s.p,.10,.28);if(t!=null)s.fx.push(s.tile('me',o.tool,s.me.x+30,Y,BIG*cl(t*5),{edge:MINE}))}else s.fly('me',o.tool,s.L+20,s.R-34,.10,.25,{lob:false});s.my.used=.12;s.crack('me',o.tool,s.R-34,Y,.25);s.pop(s.R,Y,.25,DOWN,C);s.my2.used=.44;s.use(o.tool2,.44,.55);s.strike(.70,s.R,s.near(o.tool2)?s.R-C-1:s.L)},
  through(s,o){up(s,9);const n=s.near(o.tool);for(const a of[.10,.52]){if(n){if(s.p>a-.02&&s.p<a+.36){s.me.x=keys(s.p,[a,s.L],[a+.13,s.R-C-1],[a+.24,s.R-C-1],[a+.34,s.L]);const t=span(s.p,a,a+.17);if(t!=null)s.fx.push(s.tile('me',o.tool,s.me.x+30,Y,BIG*cl(t*5),{edge:MINE}))}}else s.fly('me',o.tool,s.L+20,s.R-14,a,a+.15);s.pop(s.R-16,Y,a+.15,MINE);s.hits.push(a+.15)}},
  walk(s){if(s.T.is.includes('wall')){const x=s.R-50;s.under.push(s.tile('foe',s.T,x,Y,BIG+6,{edge:DOWN,a:.55}))}else up(s,9);s.strike(.28,s.R,s.L,4,.14)},
  wait(s,o){up(s,.44);const x=s.R-34,wall=s.T.is.includes('wall');if(wall)s.guard(s.T,s.R-50,-.1,.40,.18,'foe');if(s.far){const q=span(s.p,.09,.18),r=span(s.p,.18,.28);if(q!=null)s.fx.push({k:'dart',x:mix(s.L+30,wall?s.R-76:x,q),y:Y});if(r!=null)s.fx.push({k:'dart',x:(wall?s.R-76:x)-14*r,y:Y-28*r,a:1-r,rot:-.9})}else{s.me.x=keys(s.p,[.06,s.L],[.17,s.R-C-2],[.28,s.L]);const t=span(s.p,.17,.28);if(t!=null)s.foe.x=s.R+8*Math.sin(t*Math.PI)}s.pop(wall?s.R-50:s.R,Y,.18,'#9aa0a6',wall?BIG:C,14);if(s.p<.50&&s.p>.24)s.me.dim=1;s.strike(.62,s.R,s.L)},
  miss(s,o){up(s,.46);const m=s.L+C+22,on=s.p>.04&&s.p<.48;s.foe.x=keys(s.p,[.02,s.R],[.12,m+14],[.17,m],[.22,m+14],[.29,m],[.36,m+14],[.44,m+14],[HOME,m+14],[BACK,s.R]);if(on)s.me.edge=MINE;s.my.up=[.04,.48];s.my.used=.48;for(const t of[.17,.29]){s.pop(s.L+34,Y,t,MINE,BIG);const q=span(s.p,t,t+.1);if(q!=null)s.me.x=s.L-7*Math.sin(q*Math.PI)}s.strike(.60,m+14)},
  holdoff(s,o){up(s,9);const m=mix(s.L,s.R,.62),n=s.near(o.tool);s.foe.x=keys(s.p,[.02,s.R],[.24,m],[HOME,m],[BACK,s.R]);s.my.used=.24;if(n)s.use(o.tool,.22,.33,m);else s.fly('me',o.tool,s.L+38,m-14,.20,.33);s.pop(m-16,Y,.33,MINE);s.hits.push(.33);s.stun(.34,.84);
   const from=n?m-C-1:s.L+20;s.me.x=s.p<.44?n?s.me.x:keys(s.p,[0,s.L],[.1,s.L+20]):keys(s.p,[.44,from],[.62,s.L-6],[HOME,s.L-6],[BACK,s.L])},
  range(s){const x=s.R-104;s.zone=[x,s.W,DOWN,1];up(s,9);const far=Math.max(s.L-4,Math.min(s.L+6,x-C/2-4));s.me.x=keys(s.p,[.08,x+12],[.24,far],[.92,far],[1,x+12]);if(s.p<.20||s.p>.96)s.me.edge=DOWN;s.far2=true;for(const t of[.42,.58,.74]){s.hits.push(t);const q=span(s.p,t-.09,t);if(q!=null)s.fx.push({k:'dart',x:mix(far+30,s.R-26,q),y:Y})}},
  // They come at you with it, and with every hit one more sits on you.
  trade(s,o){const n=Math.min(6,+s.T.scene.split(' ')[1]||3),by=s.far?s.L+34:s.R-C-1;s.me.x=keys(s.p,[.04,s.L],[.14,by],[.50,by],[.62,s.L]);
   for(let i=0;i<Math.min(n,3);i++){const t=.17+i*.10;s.hits.push(t);if(s.far){const q=span(s.p,t-.06,t);if(q!=null)s.fx.push({k:'dart',x:mix(by+30,s.R-26,q),y:Y})}}
   for(let i=0;i<n;i++){const t=.18+.28*(i+1)/n,g=keys(s.p,[t,0],[t+.03,1.35],[t+.05,1],[.80,1],[.88,0]);if(g>0)s.fx.push(s.tile('foe',s.T,s.me.x+(i-(n-1)/2)*Math.min(19,60/n),s.me.y-CH/2+11,17*g,{bare:true,edge:i==n-1?DOWN:'#141517',tiny:true}))}
   s.hurts.push(.18+.28/n);if(s.p>.46&&s.p<.62)s.me.edge=DOWN;s.their.live=1},
  cancel(s,o){const x=s.R-6;up(s,.34);s.their.cast=[-.02,.34];for(const t of[.08,.16,.24]){s.hurts.push(t)}for(let i=0;i<3;i++){const q=span(s.p,.02+i*.08,.09+i*.08);if(q!=null)s.fx.push(s.tile('foe',s.T,mix(x-30,s.L+20,q),Y-8+8*i,17,{a:.9,bare:true}))}
   s.my.used=.22;s.use(o.tool,.22,.33);s.crack('foe',s.T,x-22,Y,.34);s.strike(.56,s.R,s.near(o.tool)?s.R-C-1:s.L)},
  nodash(s,o){const x=s.R-92;s.zone=[x,s.W,DOWN,1];up(s,9);const by=x-C/2+8;s.my.held=9;s.me.x=keys(s.p,[.16,s.L],[.27,by],[.38,by-26],[.46,s.L]);const t=span(s.p,.16,.34);if(t!=null)s.fx.push(s.tile('me',o.tool,s.me.x+30,Y,BIG*.9*cl(t*5),{edge:MINE}));s.crack('me',o.tool,by+30,Y,.34);s.pop(x,Y,.27,DOWN);s.hurts.push(.28)},
 };
 F.spells=F.through;F.parryspin=F.parry;
 // Nothing of yours helps: the ability itself, and when you may go in or have to leave.
 const G={
  miss(s){sidestep(s);miss(s);s.strike(.58,s.R,s.L+12,3)},
  take(s){incoming(s,s.L+20);s.hurts.push(.29);s.pop(s.L+16,Y,.29,DOWN);s.strike(.50,s.R,s.L,3)},
  used(s){s.rush(mix(s.L,s.R,.62),.12,.26);s.strike(.48,mix(s.L,s.R,.62),s.L,4)},
  over(s){up(s,.46);if(s.T.is.includes('gone')||/mist|fly|pool|hide/.test(s.T.scene))s.foe.a=1-.7*keys(s.p,[0,1],[.44,1],[.49,0],[.93,0],[1,1]);s.me.x=keys(s.p,[0,s.L],[.10,s.L],[.18,s.L-6],[.46,s.L-6],[.52,s.L]);if(s.p<.46)s.me.dim=1;s.strike(.62,s.R,s.L,3)},
  barin(s){s.their.fill=keys(s.p,[.04,0],[.42,1],[.92,1],[1,0]);s.me.x=s.L;s.stun(.46,.90);s.pop(s.R,Y,.44,DOWN,C);s.strike(.60,s.R,s.L,3)},
  bar(s){const m=s.far?s.L+30:s.R-C-1;s.their.fill=keys(s.p,[0,.35],[.46,1],[.90,1],[1,.35]);s.me.x=keys(s.p,[0,m],[.34,m],[.48,s.L-4],[.90,s.L-4],[1,m]);s.zone=[s.R-104,s.W,DOWN,keys(s.p,[.44,0],[.50,1],[.88,1],[.94,0])];if(s.p>.42&&s.p<.9)s.foe.edge=DOWN;s.hits.push(.10,.24);const t=span(s.p,.52,.80);if(t!=null)s.fx.push(s.tile('foe',s.T,s.R-64,Y,BIG*cl(t*6)*cl((1-t)*5),{edge:DOWN}))},
  leave(s){const x=s.R-104;s.zone=[x,s.W,DOWN,keys(s.p,[.14,0],[.24,1],[.86,1],[.94,0])];s.their.up=[.12,.88];s.me.x=keys(s.p,[.08,x+26],[.28,s.L-4],[.88,s.L-4],[1,x+26]);if(s.p>.12&&s.p<.24)s.me.edge=DOWN;s.foe.x=keys(s.p,[.36,s.R],[.44,s.R-34],[.56,s.R],[1,s.R]);const t=span(s.p,.36,.58);if(t!=null)s.fx.push(s.tile('foe',s.T,s.foe.x-34,Y,BIG*cl(t*6)*cl((1-t)*5),{edge:DOWN}));s.pop(s.R-68,Y,.45,DOWN)},
  soak(s){up(s,.50);s.pop(s.R,Y,.17,'#9aa0a6',C,14);if(s.far){const q=span(s.p,.08,.17),r=span(s.p,.17,.27);if(q!=null)s.fx.push({k:'dart',x:mix(s.L+30,s.R-32,q),y:Y});if(r!=null)s.fx.push({k:'dart',x:s.R-32-14*r,y:Y-28*r,a:1-r,rot:-.9})}else s.me.x=keys(s.p,[.05,s.L],[.16,s.R-C-2],[.28,s.L]);if(s.p>.26&&s.p<.52)s.me.dim=1;s.strike(.66,s.R,s.L)},
  thorns(s){up(s,.54);if(s.far){const q=span(s.p,.06,.15);if(q!=null)s.fx.push({k:'dart',x:mix(s.L+30,s.R-32,q),y:Y})}else s.me.x=keys(s.p,[.05,s.L],[.15,s.R-C-1],[.26,s.L]);s.fly('foe',s.T,s.R-30,s.me.x+20,.16,.26,{lob:false,z:26});s.hurts.push(.26);if(s.p>.28&&s.p<.55)s.me.dim=1;s.strike(.68)},
  hide(s){s.their.up=[.10,.62];s.foe.a=1-.86*keys(s.p,[.10,0],[.18,1],[.52,1],[.58,0]);const m=s.L+84;s.foe.x=keys(s.p,[.20,s.R],[.50,m],[.62,m],[.80,s.R]);s.me.x=keys(s.p,[.14,s.L+44],[.36,s.L-6],[.90,s.L-6],[1,s.L+44])},
  clone(s){const g=keys(s.p,[.08,0],[.20,1],[.62,1],[.70,0]),d=36*g;s.foe.x=s.R-d*2+keys(s.p,[.62,0],[.70,0],[.80,0]);s.foe.y=Y;if(g>0)s.under.push({k:'card',who:'foe',x:s.R,y:Y,a:s.p>.56?cl((.70-s.p)*7):cl(g*1.4)});s.their.up=[.06,.62];if(s.p<.6)s.me.dim=1;s.strike(.82,s.foe.x,s.L,1)},
  // It's on the ground or on you.
  spot(s){const x=mix(s.L,s.R,.52);s.fly('foe',s.T,s.R-20,x,.06,.18,{lob:true,y1:Y+14});s.zone=[x-44,x+44,DOWN,keys(s.p,[.16,0],[.20,1],[.84,1],[.90,0])];if(s.p>.18&&s.p<.88)s.under.push(s.tile('foe',s.T,x,Y+14,BIG,{edge:DOWN}));s.their.used=.08;s.me.x=keys(s.p,[.22,s.L],[.34,Math.min(s.L+22,x-76)],[.44,s.L-6],[HOME,s.L-6],[BACK,s.L]);if(s.p>.28&&s.p<.42)s.me.edge=DOWN},
  bomb(s){const g=keys(s.p,[.16,0],[.20,1.2],[.23,1],[.60,1],[.62,0]);s.fly('foe',s.T,s.R-20,s.L+50,.06,.17,{lob:false});s.their.used=.08;s.me.x=keys(s.p,[.22,s.L+44],[.44,s.L-6],[HOME,s.L-6],[BACK,s.L+44]);if(g>0)s.fx.push(s.tile('foe',s.T,s.me.x,s.me.y-20,26*g*(1+.10*Math.sin(s.p*90)),{edge:DOWN}));s.pop(s.me.x,Y-20,.61,DOWN,26,50);s.hurts.push(.61)},
 };
 function plain(o){const[st,k]=o.t.scene.split(' ');if(st=='stack')return F.trade;if(G[st])return G[st];if(k=='shield'||k=='mist')return G.soak;if(k=='thorns')return G.thorns;if(k=='hide'||k=='smoke')return G.hide;if(k=='clone')return G.clone;if(k=='bomb')return G.bomb;if(['cage','circle','mines','keg'].includes(k))return G.spot;return G.leave}

 function play(o,p,W,edge=EDGE){
  const s=stage(o,p,W,edge),{L,R}=s;(o.plain?plain(o):F[o.scene])(s,o);
  const life=ts=>{let v=1,lag=1;for(const t of ts){v-=.21*cl((p-t)*60);lag-=.21*ease(cl((p-t-.05)*12))}const r=ease(cl((p-.92)*14));return[mix(v,1,r),mix(lag,1,r)]};
  const feel=(c,ts,d)=>{c.a??=1;for(const t of ts){const q=span(p,t,t+.09);if(q!=null){c.flash=Math.max(c.flash??0,1-q);c.x+=d*6*Math.sin(q*Math.PI)}}[c.hp,c.lag]=life(ts)};
  feel(s.me,s.hurts,-1);feel(s.foe,s.hits,1);
  const m=[];if(s.zone&&s.zone[3]>0)m.push({k:'zone',x0:s.zone[0],x1:s.zone[1],c:s.zone[2],a:s.zone[3]});
  m.push(...s.under,{k:'card',who:'foe',...s.foe},{k:'card',who:'me',...s.me});
  // Each ability waits at the corner of whoever owns it: lit when it's ready, grey and counting once it's used.
  const dock=(who,ab,d,x,y)=>{const back=p>.95,used=d.used!=null&&p>=d.used&&!back,on=d.up&&p>=d.up[0]&&p<d.up[1]||d.up&&d.up[1]>1,held=d.held&&(p<d.held||back),hot=on?1:0;
   m.push(s.tile(who,ab,x,y,D+(on?7:0),{dock:ab==o.tool2?2:1,on,a:(who=='me'?s.me.a:s.foe.a)??1,cool:used?1-.35*cl((p-d.used)/.7):0,secs:used&&who=='foe'&&ab.back?ab.back:0,grey:used,held,edge:used?0:held?HOLD:on?who=='me'?MINE:DOWN:0,run:on&&d.up[1]<=1&&d.up[0]<0?1-cl((p-0)/d.up[1]):0,fill:d.fill}))};
  const c=x=>s.me.x-x,f=x=>s.foe.x+x;
  dock('foe',o.t,s.their,f(26),s.foe.y+30);if(o.tool)dock('me',o.tool,s.my,c(26),s.me.y+30);if(o.tool2)dock('me',o.tool2,s.my2,c(26),s.me.y-4);
  if(s.their.cast){const[a,b]=s.their.cast;if(p<b)m.push({k:'cast',x:s.foe.x,y:Y-CH/2-17,full:cl(.35+p*1.1)})}
  return m.concat(s.fx,s.over??[])}

 // ---- Drawing it ------------------------------------------------------------------------------------------------------
 const box=(g,x,y,w,h,r)=>{g.beginPath();g.roundRect(x,y,w,h,r)};
 function pic(g,im,z,r,{grey,half,cut=0}={}){g.save();box(g,half==1?0:-z/2,-z/2,half?z/2:z,z,half?0:r);g.clip();if(grey)g.filter='grayscale(1) brightness(1.15)';if(im?.complete&&im.naturalWidth){const n=im.naturalWidth*(1-2*cut);g.drawImage(im,im.naturalWidth*cut,im.naturalWidth*cut,n,n,-z/2,-z/2,z,z)}else{g.fillStyle='#2b2f33';g.fillRect(-z/2,-z/2,z,z)}g.restore()}
 // A card is the middle of the splash, from just above the face down.
 function card(g,im,grey){g.save();box(g,-C/2,-CH/2,C,CH,8);g.clip();if(grey)g.filter='grayscale(1) brightness(.72)';if(im?.complete&&im.naturalWidth){const cut=im.naturalWidth<im.naturalHeight,h=im.naturalHeight*(cut?1:.52),w=h*C/CH;g.drawImage(im,(im.naturalWidth-w)/2,cut?0:im.naturalHeight*.06,w,h,-C/2,-CH/2,C,CH)}else{g.fillStyle='#2b2f33';g.fillRect(-C/2,-CH/2,C,CH)}g.restore()}
 function paint(g,marks,k,face,icon){
  const cv=g.canvas;g.setTransform(1,0,0,1,0,0);g.clearRect(0,0,cv.width,cv.height);g.setTransform(k,0,0,k,0,0);g.imageSmoothingQuality='high';
  const put=(x,y,rot=0)=>{g.save();g.translate(x,y);if(rot)g.rotate(rot)};
  for(const m of marks){g.globalAlpha=cl(m.a??1);
   if(m.k=='zone'){const l=g.createLinearGradient(m.x0,0,m.x1,0),e=m.x1>cv.width/k-2,b=m.x0<2;l.addColorStop(0,m.c+(b?'08':'38'));l.addColorStop(1,m.c+(e?'08':'38'));g.fillStyle=l;g.globalAlpha=m.a;g.fillRect(m.x0,0,m.x1-m.x0,H);g.fillStyle=m.c;g.globalAlpha=.75*m.a;for(const x of[m.x0,m.x1])if(x>1&&x<cv.width/k-1)for(let y=6;y<H-4;y+=11)g.fillRect(x-1,y,2,6)}
   else if(m.k=='spot'){put(m.x,m.y-6);g.strokeStyle=DOWN;g.globalAlpha=m.a*2;g.lineWidth=2;g.setLineDash([6,5]);box(g,-C/2,-CH/2,C,CH,8);g.stroke();g.setLineDash([]);g.restore()}
   else if(m.k=='ring'){put(m.x,m.y);g.strokeStyle=m.c;g.lineWidth=m.w;box(g,-m.z/2,-m.z/2,m.z,m.z,m.z*.18);g.stroke();g.restore()}
   else if(m.k=='dart'){put(m.x,m.y,m.rot);const l=g.createLinearGradient(-16,0,8,0);l.addColorStop(0,'#ffffff00');l.addColorStop(1,'#fff');g.fillStyle=l;box(g,-16,-2,24,4,2);g.fill();g.restore()}
   else if(m.k=='cast'){g.fillStyle='#0b0c0d';box(g,m.x-C/2,m.y,C,5,2);g.fill();g.fillStyle='#e8d9a0';box(g,m.x-C/2+1,m.y+1,(C-2)*m.full,3,1);g.fill()}
   else if(m.k=='card'){const a=cl((m.a??1)*(m.dim?.62:1));g.globalAlpha=a;put(m.x,m.y,m.rot);if(m.s)g.scale(m.s,m.s);card(g,face(m.who),m.grey);g.strokeStyle='#ffffff30';g.lineWidth=1;box(g,-C/2+.5,-CH/2+.5,C-1,CH-1,7.5);g.stroke();if(m.flash){g.globalAlpha=a*.42*m.flash;g.fillStyle='#fff';box(g,-C/2,-CH/2,C,CH,8);g.fill();g.globalAlpha=a}
     if(m.edge){g.strokeStyle=m.edge;g.lineWidth=3;box(g,-C/2-1,-CH/2-1,C+2,CH+2,9);g.stroke()}g.restore();
     if(!m.bare&&m.hp!=null){const x=m.x-C/2,y=m.y-CH/2*(m.s??1)-10;g.fillStyle='#0b0c0d';box(g,x,y,C,7,2);g.fill();g.fillStyle='#fff';g.fillRect(x+1,y+1,(C-2)*m.lag,5);g.fillStyle=m.who=='me'?'#57c274':'#e2574a';g.fillRect(x+1,y+1,(C-2)*m.hp,5)}}
   else if(m.k=='tile'){const z=m.z;if(z<2)continue;put(m.x,m.y,m.rot);
     if(!m.half&&!m.bare){g.fillStyle='#141517';box(g,-z/2-2,-z/2-2,z+4,z+4,z*.18+2);g.fill()}
     pic(g,icon(m.who,m),z,z*.18,{grey:m.grey,half:m.half});
     const pie=(full,c)=>{g.save();box(g,-z/2,-z/2,z,z,z*.18);g.clip();g.fillStyle=c;g.beginPath();g.moveTo(0,0);g.arc(0,0,z,-Math.PI/2-full*Math.PI*2,-Math.PI/2);g.fill();g.restore()};
     if(m.cool){pie(1,'#05070a55');pie(m.cool,'#05070a70')};if(m.run)pie(1-m.run,'#05070a99');if(m.fill!=null)pie(1-m.fill,'#05070abb');
     if(m.held){g.fillStyle='#05070a99';box(g,-z/2,-z/2,z,z,z*.18);g.fill();g.fillStyle=HOLD;g.fillRect(-z*.17,-z*.2,z*.12,z*.4);g.fillRect(z*.05,-z*.2,z*.12,z*.4)}
     if(m.edge){g.strokeStyle=m.edge;g.lineWidth=m.tiny?1.5:2;box(g,-z/2-1,-z/2-1,z+2,z+2,z*.18+1);g.stroke()}
     g.textAlign='center';g.textBaseline='middle';
     if(m.secs){g.fillStyle='#fff';g.font=`600 ${z*.5}px Barlow, sans-serif`;g.fillText(m.secs,0,1)}
     else if(!m.bare&&!m.half&&!m.held&&m.key!='P'){const b=Math.max(11,z*.36);g.fillStyle=INK;box(g,z/2-b+3,z/2-b+3,b,b,3);g.fill();g.fillStyle='#141517';g.font=`600 ${b*.8}px Barlow, sans-serif`;g.fillText(m.key,z/2-b/2+3,z/2-b/2+3.8)}
     g.restore()}
  }
  g.globalAlpha=1}
 // The one frame that says most, for when it stands still.
 const still=o=>o.plain?({miss:.27,used:.30,over:.30,take:.27,barin:.5,bar:.55,stack:.48}[o.t.scene.split(' ')[0]]??.40):({parry:.27,parryspin:.27,hop:.27,free:.33,dash:.27,after:.52,field:.29,stop:.29,push:.42,land:.40,retreat:.40,keep:.20,hold:.30,bait:.30,pop:.30,through:.22,walk:.30,wait:.30,miss:.20,holdoff:.36,range:.55,trade:.47,cancel:.31,nodash:.29}[o.scene]??.31);
 return{play,paint,still,H,SECONDS,scenes:Object.keys(F)};
})();
if(typeof module!='undefined')module.exports=PLAY;
