// The lane drawings, one per cue: what their ability looks like, then what you do about it.
// Everything ends up as five basic marks (token, line, disc, filled shape, glow), so the app's two renderers only need those.
// marks("miss hook blood", p) is what stands where at p (0 to 1) of a four-second loop, on a stage of 194 by 62.
const W=194,H=62,Y=38,R=19,FOE=150,TAU=Math.PI*2;
const TINT={blood:'#ff6b5e',fire:'#ff9d4a',gold:'#f3ca62',light:'#fff0b8',earth:'#c9a27a',poison:'#c3d94e',nature:'#8fcf6a',spirit:'#5fe0c4',wind:'#c4ece6',water:'#4fbff0',frost:'#9adcff',arcane:'#7f9dff',void:'#b685ff',shadow:'#9d93c4',pink:'#ff93cf',steel:'#c9d2de'};
const GOOD='#6fd08c',BAD='#ff7b6b',WHITE='#ffffff';
const cl=(x,a=0,b=1)=>Math.min(b,Math.max(a,x)),mix=(a,b,t)=>a+(b-a)*t,ease=t=>{t=cl(t);return t*t*(3-2*t)};
const keys=(p,...k)=>{if(p<=k[0][0])return k[0][1];for(let i=1;i<k.length;i++)if(p<=k[i][0])return mix(k[i-1][1],k[i][1],ease((p-k[i-1][0])/(k[i][0]-k[i-1][0])));return k[k.length-1][1]};
const span=(p,a,b)=>p<a||p>b?null:(p-a)/(b-a);                       // How far into a stretch of the loop, or null outside it.
const wave01=(p,n=1)=>(1-Math.cos(p*TAU*n))/2;
// Basic marks: a line, a disc, a filled shape, a soft glow and a champion.
const line=(pts,w,c,a=1)=>({k:'line',pts,w,c,a}),disc=(x,y,r,c,a=1,ry=r)=>({k:'disc',x,y,rx:r,ry,c,a}),poly=(pts,c,a=1)=>({k:'poly',pts,c,a}),glow=(x,y,r,c,a=1,ry=r)=>({k:'glow',x,y,rx:r,ry,c,a}),tok=(who,x,y=Y,o={})=>({k:'tok',who,x,y,s:1,a:1,edge:null,glow:0,...o});
const arc=(x,y,rx,ry,a=0,b=TAU,n=20)=>Array.from({length:n+1},(_,i)=>{const t=mix(a,b,i/n);return[x+Math.cos(t)*rx,y+Math.sin(t)*ry]});
const oval=(x,y,r,c,w=2.5,a=1,ry=r)=>line(arc(x,y,r,ry),w,c,a);
// Building blocks
const lite=(c,t=.45)=>'#'+[1,3,5].map(i=>Math.round(mix(parseInt(c.slice(i,i+2),16),t<0?0:255,Math.abs(t))).toString(16).padStart(2,'0')).join('');
const put=(pts,x,y,s=1,g=0)=>{const C=Math.cos(g)*s,S=Math.sin(g)*s;return pts.map(([a,b])=>[x+a*C-b*S,y+a*S+b*C])};
const ribbon=(pts,w0,w1,c,a=1)=>{const L=[],Q=[],n=pts.length-1;pts.forEach(([x,y],i)=>{const u=pts[Math.max(0,i-1)],v=pts[Math.min(n,i+1)],d=Math.hypot(v[0]-u[0],v[1]-u[1])||1,w=mix(w0,w1,i/n)/2;L.push([x-(v[1]-u[1])/d*w,y+(v[0]-u[0])/d*w]);Q.unshift([x+(v[1]-u[1])/d*w,y-(v[0]-u[0])/d*w])});return poly([...L,...Q],c,a)};
const sweep=(x,y,rx,ry,a,b,w,c,al=1)=>ribbon(arc(x,y,rx,ry,a,b,12),.4,w,c,al);                      // An arc that starts thin: something turning.
const moon=(x,y,rx,ry,half,thick,c,a=1)=>{const o=arc(x,y,rx,ry,Math.PI-half,Math.PI+half,14),n=o.length-1;return poly([...o,...o.map(([u,v],i)=>[u+thick*Math.sin(i/n*Math.PI),v]).reverse()],c,a)}; // Thick in the middle, pointing left.
const lens=(x,y,l,w,c,a=1,g=0)=>poly(put([[-l*.5,0],[-l*.2,-w*.5],[l*.5,0],[-l*.2,w*.5]],x,y,1,g),c,a);
const spiky=(x,y,n,r0,r1,g,c,a=1)=>poly(Array.from({length:n*2},(_,i)=>{const t=g+i*Math.PI/n,r=i%2?r0:r1;return[x+Math.cos(t)*r,y+Math.sin(t)*r]}),c,a);
const HEART=Array.from({length:18},(_,i)=>{const t=i/18*TAU;return[.062*16*Math.sin(t)**3,-.062*(13*Math.cos(t)-5*Math.cos(2*t)-2*Math.cos(3*t)-Math.cos(4*t))]});
const DROP=Array.from({length:12},(_,i)=>{const t=i/12*TAU;return[Math.sin(t)*(1-Math.cos(t))*.55,-Math.cos(t)*-1]}).map(([x,y])=>[x,-y]);
const LEAF=[[-1,0],[-.4,-.5],[.3,-.45],[1,0],[.3,.45],[-.4,.5]],SHARD=[[-.9,.2],[-.1,-.8],[.9,-.1],[.1,.6]];
// What comes off an ability depends on what it's made of.
const MAT=Object.fromEntries(Object.entries({ember:'fire',drop:'blood water poison',shard:'frost earth',leaf:'nature',streak:'wind spirit',wisp:'shadow void',heart:'pink',spark:'gold light arcane steel'}).flatMap(([m,l])=>l.split(' ').map(t=>[TINT[t],m])));
const bit=(c,x,y,s,g,a)=>{const m=MAT[c]??'spark';
 return m=='ember'?disc(x,y,s*.75,s>2.4?lite(c,.35):c,a):m=='drop'?poly(put(DROP,x,y,s*1.05,g*.3),c,a):m=='shard'?poly(put(SHARD,x,y,s*1.25,g),lite(c,.25),a):m=='leaf'?poly(put(LEAF,x,y,s*1.4,g),c,a):m=='streak'?lens(x,y,s*4,s*.8,lite(c,.3),a,0):m=='wisp'?glow(x,y,s*2.4,c,a):m=='heart'?poly(put(HEART,x,y,s*1.1,Math.sin(g)*.4),c,a):spiky(x,y,4,s*.4,s*1.5,g,lite(c,.4),a)};
const LIFT={ember:-14,drop:12,shard:10,leaf:5,streak:0,wisp:-9,heart:-10,spark:2};
const rnd=i=>{const v=Math.sin(i*127.1+11.7)*43758.5;return v-Math.floor(v)};
let room=99;                                                             // How far it is from whoever threw it: nothing trails over their face.
const wake=(x,y,t,c,len=40,n=6,wide=7)=>room<8?[]:Array.from({length:n},(_,i)=>{const u=(t*4+i/n)%1;return bit(c,x+5+u*Math.min(len,room),y+(rnd(i)-.5)*2*wide*(.4+u)+LIFT[MAT[c]??'spark']*u*.5,2.7*(1-u*.6),i*2+t*9,(1-u)*.9)});
const trail=(x,y,l,w,c,a=.55,len=Math.min(l,Math.max(3,room)))=>[poly([[x,y-w/2],[x+len*.35,y-w*.3],[x+len,y],[x+len*.35,y+w*.3],[x,y+w/2]],c,a*.55),poly([[x,y-w/4],[x+len*.6,y],[x,y+w/4]],lite(c),a)];
// A hit. White is your own hand: a slash and a star. Colours are abilities: a flash, a ring and pieces flying off.
const burst=(x,y,t,c)=>{if(t==null)return[];const o=1-t,e=1-o*o*o;
 if(c==WHITE)return[sweep(x-3,y+2,15,17,-2.3+e*1.2,-.6+e*2.1,4.5*o,WHITE,o),spiky(x,y,4,2.5*o,(5+9*e)*Math.min(1,o*2.2),.4,WHITE,Math.min(1,o*1.6)),...[0,1,2,3].map(i=>{const g=i*TAU/4+.9,r=6+13*e;return lens(x+Math.cos(g)*r,y+Math.sin(g)*r,7*o,2,'#ffe9b8',o,g)})];
 return[glow(x,y,12+20*e,c,.75*o),...t<.35?[spiky(x,y,7,4,17*(1-t),.2,WHITE,.9-t*2)]:[],oval(x,y,5+16*e,lite(c,.3),3.6*o*o+.2,o*o),...Array.from({length:8},(_,i)=>{const g=i*TAU/8+rnd(i),r=6+(12+9*rnd(i+9))*e;const X=x+Math.cos(g)*r,V=y+Math.sin(g)*r+LIFT[MAT[c]??'spark']*t*t,A=Math.min(1,o*1.8);return MAT[c]=='streak'?sweep(x,y,r+3,r*.8+3,g,g+1.1,3.4*o+.4,lite(c,.45),A):bit(c,X,V,3.2*(1-t*.6),g+t*5,A)})]};
// Gathering before it goes: pieces pull in to the hand.
const gather=(x,y,u,c)=>[glow(x,y,7+9*u,c,.75*u),...[0,1,2,3,4].map(i=>{const g=i*TAU/5+u*2.4,r=(1-u)*18+3;return bit(c,x+Math.cos(g)*r,y+Math.sin(g)*r*.8,2.3*u+.6,g,u)}),disc(x,y,3.4*u,lite(c,.6),u)];
const flash=(x,y,u,c)=>[glow(x,y,17,c,.7*(1-u)),spiky(x,y,6,3*(1-u),13*(1-u*.6),u*.5,lite(c,.6),1-u),oval(x,y,5+10*u,c,2.6*(1-u)+.2,1-u,(5+10*u)*1.3)];
const star=(x,y,r,c,a=1,n=4,rot=0)=>[spiky(x,y,n,r*.42,r*1.15,rot,c,a)];

// Things that fly from them to you. t is how far (0 to 1), x,y the front. Heads point left.
const SHOT={
 orb:({x,y,c,t})=>[...trail(x,y,42,14,c),...wake(x,y,t,c),glow(x,y,19,c,.75),disc(x,y,7.6,c),sweep(x,y,10.5,8.5,t*22,t*22+2.4,3,lite(c,.35),.95),sweep(x,y,8.5,10.5,t*22+Math.PI,t*22+Math.PI+2.2,2.4,lite(c,.55),.8),disc(x-.6,y-.4,4.3,lite(c,.6)),disc(x-2.2,y-2.2,1.6,WHITE)],
 heart:({x,y,c,t})=>{const s=11*(1+.13*Math.sin(t*34));return[...trail(x+3,y,40,13,c),...wake(x+4,y,t,c,42,6,8),glow(x,y,21,c,.75),poly(put(HEART,x,y,s*1.12),lite(c,-.35)),poly(put(HEART,x,y-.5,s),c),poly(put(HEART,x-1.8,y-2.6,s*.42),lite(c,.6),.9)]},
 bolt:({x,y,c,t})=>[...trail(x+4,y,50,9,c,.7),...wake(x+6,y,t,c,44,5,4),glow(x+2,y,15,c,.7,10),lens(x+6,y,34,9.5,c),lens(x+4,y,24,5,lite(c,.7))],
 spear:({x,y,c,t})=>[...trail(x+10,y,52,8,c,.45),...wake(x+18,y,t,c,36,4,5),ribbon([[x+8,y],[x+44,y]],3.4,2,lite(c,-.3)),line([[x+10,y-.7],[x+40,y-.7]],1,lite(c,.3),.9),poly([[x-6,y],[x+7,y-6.5],[x+12,y],[x+7,y+6.5]],c),poly([[x-6,y],[x+7,y-6.5],[x+9,y]],lite(c,.55)),poly([[x+12,y],[x+17,y-4],[x+15,y],[x+17,y+4]],c)],
 arrow:({x,y,c,t})=>[...trail(x+8,y,58,22,c,.55),...wake(x+14,y,t,c,44,8,12),glow(x+4,y,24,c,.7,18),ribbon([[x+4,y],[x+40,y]],5,2.5,lite(c,-.15)),poly([[x-9,y],[x+15,y-14],[x+8,y],[x+15,y+14]],c),poly([[x-9,y],[x+15,y-14],[x+8,y]],lite(c,.6)),...[-1,1].map(d=>poly([[x+30,y],[x+37,y+d*8],[x+43,y+d*8],[x+38,y]],lite(c,.25)))],
 blade:({x,y,c,t})=>{const g=-t*26;return[...trail(x,y,34,8,c,.4),...wake(x+5,y,t,c,32,4,6),glow(x,y,15,c,.45),...[0,1].map(i=>sweep(x,y,12,12,g+i*Math.PI+.5,g+i*Math.PI+2.4,3,c,.45)),poly([0,1,2,3].flatMap(i=>{const h=g+i*TAU/4;return[[x+Math.cos(h)*12.5,y+Math.sin(h)*12.5],[x+Math.cos(h+.62)*4.2,y+Math.sin(h+.62)*4.2]]}),lite(c,.25)),disc(x,y,3.3,lite(c,-.5)),disc(x,y,1.5,WHITE)]},
 roll:({x,y,c,t})=>[...[0,1,2,3,4].map(i=>{const u=(t*5+i/5)%1;return glow(x+12+u*32,y+12-u*7,5+6*u,c,.45*(1-u))}),disc(x,y-2,14,lite(c,-.35)),disc(x-1,y-3,12.4,c),...[0,1,2].map(i=>{const g=-t*13+i*TAU/3;return disc(x-1+Math.cos(g)*7,y-3+Math.sin(g)*7,3,lite(c,-.3),.8)}),sweep(x-1,y-3,10.5,10.5,Math.PI*1.45,Math.PI*.95,3,lite(c,.65),.9),...[0,1].map(i=>ribbon([[x+16,y+4-i*11],[x+42+i*6,y+4-i*11]],2.6,.2,c,.5))],
 wave:({x,y,c,t})=>[glow(x+6,y-3,26,c,.5,24),...[2,1,0].map(i=>moon(x+17+i*9,y-3,17-i*1.5,23-i*4,1.25,7-i*1.6,i?c:lite(c,.2),1-i*.3)),moon(x+17,y-3,17,21,1.05,2.6,WHITE,.85),...wake(x+8,y-3,t,c,38,6,15)],
 tornado:({x,y,c,t})=>[glow(x,y-6,24,c,.4,26),...[0,1,2,3,4,5,6].map(i=>{const w=4+i*2.7,o=Math.sin(t*20+i*.8)*(1.2+i*.35);return poly(arc(x+o,y+13-i*6.2,w,2.6+i*.3,0,TAU,14),c,.28+.03*i)}),...[0,1,2,3,4,5,6].map(i=>{const w=4.5+i*2.8,o=Math.sin(t*20+i*.8)*(1.2+i*.35),g=t*30+i*1.3;return sweep(x+o,y+13-i*6.2,w,3+i*.3,g,g+2.7,2.8,i%2?WHITE:lite(c,.4),.95)}),...[0,1,2,3].map(i=>{const g=t*17+i*TAU/4,h=(i*.29+t*2)%1;return bit(c,x+Math.cos(g)*(7+16*h),y+12-h*38,1.8,g,.5+.5*Math.sin(g))})],
 volley:({x,y,c,t})=>[0,1,2,3].flatMap(i=>{const a=cl(t*9-i*.9),X=x+i*12,V=y-8+[0,9,3,14][i];return[ribbon([[X+4,V],[X+30,V]],3.6,.2,c,.45*a),lens(X+2,V,19,5.6,c,a),lens(X,V,13,2.6,lite(c,.75),a)]}),
 pair:({x,y,c,t})=>{const g=-t*20,hot=t>.68;return[...[-16,12].flatMap((d,i)=>[ribbon([[x,y+d],[x+34,y+d]],4,.2,c,.4),glow(x,y+d,9,c,.6),poly(put([[-9,0],[0,-3],[9,0],[0,3]],x,y+d,1,g+i),lite(c,.35)),disc(x,y+d,1.8,WHITE)]),line(Array.from({length:7},(_,i)=>[x+(i%2?1:-1)*(hot?3.4:1.2)*Math.sin(t*40+i),y-16+i*28/6]),hot?3:1.4,hot?WHITE:c,hot?1:.5),...hot?[line([[x,y-16],[x,y+12]],8,c,.35)]:[]]},
};
// Things still tied to them, or that cover the whole way at once.
const REACH={
 hook:({x0,x,y,c,t=0})=>{const n=Math.max(0,Math.floor((x0-x-12)/6.4));return[...Array.from({length:n},(_,i)=>{const X=x+15+i*6.4,v=y+Math.sin(i*.9+t*16)*.9;return i%2?line([[X-2.6,v],[X+2.6,v]],2.6,lite(c,.25)):oval(X,v,3.5,c,1.8,1,2.5)}),glow(x+3,y,16,c,.6),line([[x+16,y],[x+7,y]],4.4,lite(c,-.25)),
  ...[-1,1].map(d=>poly([[x+9,y],[x+3,y+d*10],[x-8,y+d*8.5],[x-1,y+d*5.4],[x+2,y]],d<0?lite(c,.4):c)),poly([[x+10,y-3],[x-6,y],[x+10,y+3]],lite(c,.2)),disc(x+8,y,2.6,WHITE,.9)]},
 lash:({x0,x,y,c,t})=>{const P=Array.from({length:17},(_,i)=>[mix(x,x0,i/16),y+Math.sin(i/16*10+t*11)*4.6*(1-i/16)]);return[ribbon(P,12,7,c,.25),ribbon(P,6.4,3.2,c),ribbon(P,2.4,1,lite(c,.6)),glow(x,y,14,c,.75),disc(P[0][0],P[0][1],6,c),disc(P[0][0]-1.4,P[0][1]-1.4,2.4,WHITE,.9),...[0,1,2,3].map(i=>{const u=(t*3+i/4)%1,q=P[Math.min(16,Math.floor(u*16))];return bit(c,q[0],q[1]-5*Math.sin(u*9),2,u*6,.8*(1-u))})]},
 scythe:({x0,y,c,t,x1})=>{const L=x0+4-x1,a=TAU*(.40+.17*t);return[...[3,2,1].map(i=>sweep(x0+4,y,L,25,a+.12*i,a-.42+.12*i,8,c,.13*(4-i))),sweep(x0+4,y,L,25,a+.14,a-.46,9,c),sweep(x0+4,y,L+1.5,26,a+.10,a-.36,3,WHITE,.85),ribbon([[x0,y],[x0+4+Math.cos(a+.05)*L,y+Math.sin(a+.05)*25]],3,2,lite(c,-.35),.8)]},
 beam:({x0,x1,y,c,t})=>{const hot=t>.45,u=(t-.45)/.55,f=hot?(1-u)*(1+.12*Math.sin(t*70)):1,w=hot?Math.min(1,u*9):0;
  return hot?[line([[x0,y],[x1,y]],24*f*w,c,.22*f),line([[x0,y],[x1,y]],15*f*w,c,.5*f),line([[x0,y],[x1,y]],8.5*f*w,lite(c,.4),f),line([[x0,y],[x1,y]],3.8*f*w,WHITE,f),glow(x0,y,22*f,c,f),...[0,1,2,3,4,5,6].map(i=>{const v=(u*1.4+i/7)%1;return bit(c,mix(x0,x1,rnd(i+3)),y+(i%2?1:-1)*(5+15*v),2.6*(1-v),v*6,f*(1-v))})]
  :[line([[x0,y],[x1,y]],1.3,c,.25+.6*t),...gather(x0-2,y,t/.45,c)]},
 cone:({x0,x1,y,c,t})=>{const g=ease(t*1.6),f=1-cl((t-.6)/.4),L=mix(x0,x1,g),d=x0-L,fan=(k,w)=>[[x0,y-2],...arc(x0+4,y-4,d*k+4,(4+18*g)*w,Math.PI+.95,Math.PI-.95,10),[x0,y+2]];
  return[poly(fan(1,1),c,.28*f),poly(fan(.82,.7),c,.32*f),poly(fan(.6,.4),lite(c,.5),.4*f),...[-.8,-.4,0,.4,.8].map((k,i)=>{const u=(t*3+rnd(i))%1;return ribbon([[mix(x0,L,Math.min(1,u+.3)),y-3+k*19*(u+.3)*g],[mix(x0,L,u),y-3+k*19*u*g]],3.4,.3,lite(c,.5),f*(1-u*.5))}),moon(x0+4,y-4,d+4,4+18*g,1.05,5,lite(c,.35),f),moon(x0+4,y-4,d+5,4+18*g,.8,1.8,WHITE,f*.8)]},
 boomerang:({x0,x1,y,c,t})=>{const o=t<.5?ease(t*2):ease(2-t*2),x=mix(x0,x1,o),v=y+(t<.5?0:-6),g=t*30,b=t<.5?1:-1;return[...trail(x,v,34,11,c,.5).map(m=>b>0?m:{...m,pts:m.pts.map(([X,V])=>[2*x-X,V])}),glow(x,v,17,c,.65),...[0,1,2].map(i=>sweep(x,v,13,13,g+i*TAU/3-1.5,g+i*TAU/3,3,c,.4)),poly([0,1,2].flatMap(i=>{const h=g+i*TAU/3;return[[x+Math.cos(h)*13,v+Math.sin(h)*13],[x+Math.cos(h+.5)*5.5,v+Math.sin(h+.5)*5.5],[x+Math.cos(h+1.3)*3.4,v+Math.sin(h+1.3)*3.4]]}),lite(c,.25)),disc(x,v,3,WHITE,.9)]},
};
// Things that land on a spot. t runs from the warning to the hit.
const land=t=>({warn:cl(t/.7),hit:t<.7?null:(t-.7)/.3});
const FLOOR=Y+14;
const rune=(x,r,c,w,a,p)=>[glow(x,FLOOR,r*1.25,c,.35*a,r*.45),disc(x,FLOOR,r*w,c,.28*a,r*.33*w),oval(x,FLOOR,r,c,2.2,a,r*.33),...[0,1,2,3,4,5].map(i=>{const g=p*4+i*TAU/6;return line([[x+Math.cos(g)*r*.72,FLOOR+Math.sin(g)*r*.24],[x+Math.cos(g)*r*.92,FLOOR+Math.sin(g)*r*.30]],2,lite(c,.4),a*.9)})];
const spike=(x,h,w,c,lean=0,a=1)=>h<=.5?[]:[poly([[x-w/2,FLOOR+3],[x+lean,FLOOR+3-h],[x+w/2,FLOOR+3]],c,a),poly([[x-w/2,FLOOR+3],[x+lean,FLOOR+3-h],[x-w*.02,FLOOR+3]],lite(c,.45),a)];
const boom=(x,y,t,c,r=1)=>{const o=1-t,e=1-o*o*o;return[glow(x,y,(20+22*e)*r,c,.8*o),...[0,1,2,3,4,5].map(i=>{const g=i*TAU/6+.4;return disc(x+Math.cos(g)*15*e*r,y+Math.sin(g)*9*e*r-7*t,(9+4*rnd(i))*r*(1-t*.6),i%2?c:lite(c,-.35),.75*o)}),...t<.55?[spiky(x,y,8,7*r,21*r*(1-t*.6),.3,lite(c,.55),1-t*1.8)]:[],oval(x,FLOOR,(10+24*e)*r,lite(c,.3),3.4*o+.2,o,(4+8*e)*r),...Array.from({length:7},(_,i)=>{const g=-Math.PI*(i+.5)/7,q=(10+17*e)*r;return bit(c,x+Math.cos(g)*q,y+Math.sin(g)*q+14*t*t,3*o+.8,g*3+t*4,Math.min(1,o*2))})]};
const slab=(x,on,c,p=0)=>{if(on<=0)return[];const h=40*on,a=cl(on*3),B=FLOOR+6;                     // A wall standing across the lane, seen from the side.
 if(MAT[c]!='streak'&&c!=TINT.gold)return[[-9,26,-3],[7,30,3],[-3,40,-1],[3,35,2]].flatMap(([d,q,l],i)=>{const H=q*on,X=x+d;return[poly([[X-5,B-i],[X-4+l,B-H*.75],[X+l,B-H],[X+4+l,B-H*.7],[X+5,B-i]],i%2?c:lite(c,-.18),a),poly([[X-5,B-i],[X-4+l,B-H*.75],[X+l,B-H],[X,B-i]],lite(c,.5),a*.85)]});
 const e=(v,k)=>Math.sin(v*5+k-p*TAU*3)*2.6*(.4+v),up=(d,k,u,v)=>Array.from({length:11},(_,i)=>{const h1=mix(u,v,i/10);return[x+d+e(h1,k)+h1*3,B-h*h1]});
 return[glow(x,B-h/2,19,c,.55*a,h*.75),poly([...up(-9,0,0,1),...up(8,1.2,0,.94).reverse()],c,.34*a),...[[-9,0,3,1],[-3.5,.5,2.2,.75],[2.5,.9,2.2,.75],[8,1.2,2.6,.95]].map(([d,k,w,o],i)=>ribbon(up(d,k,0,i%3?1.04:.97),w,.4,i%3?lite(c,.4):WHITE,o*a)),
  ...[-6,0,5.5].map((d,i)=>{const u=(p*4+i*.37)%1;return ribbon(up(d,i,u*.8,Math.min(1,u*.8+.28)),.3,3.6,WHITE,a*Math.sin(u*Math.PI))}),oval(x,B,13,lite(c,.4),1.8,.7*a,3.4)]};
const SPOT={
 circle:({x1,c,t})=>{const{warn,hit}=land(t);if(hit==null)return rune(x1,24,c,warn,.5+.5*warn,t);const o=1-hit,w=16*Math.min(1,hit*8)*o;return[...rune(x1,24+5*hit,c,1,o,t),poly([[x1-w*1.2,FLOOR],[x1-w*.7,FLOOR-46],[x1+w*.7,FLOOR-46],[x1+w*1.2,FLOOR]],c,.45*o),poly([[x1-w*.6,FLOOR],[x1-w*.35,FLOOR-46],[x1+w*.35,FLOOR-46],[x1+w*.6,FLOOR]],lite(c,.7),.8*o),oval(x1,FLOOR,24+12*hit,lite(c,.4),3*o+.2,o,8+4*hit),...[0,1,2,3,4,5].map(i=>bit(c,x1+(rnd(i)-.5)*40,FLOOR-hit*(18+24*rnd(i+5)),2.8*o+.5,i+hit*4,o))]},
 spikes:({x1,c,t})=>{const{warn,hit}=land(t);if(hit==null)return[...rune(x1,24,c,warn,.45+.4*warn,t),...[-14,-5,5,14].map((d,i)=>disc(x1+d,FLOOR+(i%2)*2,2.5*warn,lite(c,-.3),.8,1.4*warn))];const u=cl(hit*5)*(1-cl(hit*1.7-.7));return[glow(x1,FLOOR,30,c,.6*(1-hit),12),...[[-19,20,-6],[14,24,5],[-10,31,-3],[19,17,7],[3,38,1],[-2,26,-1]].flatMap(([d,h,l])=>spike(x1+d,h*u,11,c,l)),...hit<.5?[0,1,2,3,4,5].map(i=>{const g=-Math.PI*(i+.5)/6,r=12+34*hit;return bit(c,x1+Math.cos(g)*r,FLOOR-6+Math.sin(g)*r*.8,3,g+hit*6,1-hit*2)}):[]]},
 cage:({x1,c,t})=>{const{warn,hit}=land(t),up=hit==null?0:cl(hit*5)*(1-cl(hit*2-1)),H=36*up,post=[-26,-19,-7,7,19,26].map((d,i)=>[x1+d,FLOOR+(i%5?i%2?-1:1:0)*Math.sqrt(Math.max(0,1-(d/26.1)**2))*8]);return[...rune(x1,26,c,hit==null?warn:.9,hit==null?.4+.5*warn:1-cl(hit*2-1),t),...up>0?[poly([[x1-26,FLOOR],[x1-26,FLOOR-H],[x1+26,FLOOR-H],[x1+26,FLOOR]],c,.16*up),oval(x1,FLOOR-H,26,lite(c,.3),2.2,up,8),...post.flatMap(([X,V])=>[ribbon([[X,V],[X,V-H-3]],5,2,c,up),line([[X-.8,V-2],[X-.6,V-H]],1.2,lite(c,.7),up),glow(X,V-H-3,5,c,.9*up)])]:[]]},
 lob:({x0,x1,c,t})=>{const q=cl(t/.72),hit=t<.72?null:(t-.72)/.28,at=k=>[mix(x0,x1,k),mix(Y,FLOOR,k)-Math.sin(k*Math.PI)*32];if(hit!=null)return boom(x1,FLOOR-6,hit,c);const[x,y]=at(q),T=Array.from({length:8},(_,i)=>at(Math.max(0,q-i*.045)));return[...rune(x1,19,c,q,.35+.4*q,t),disc(x,FLOOR+2,7,'#000000',.3,2.4),ribbon(T,10,.3,c,.5),glow(x,y,15,c,.7),disc(x,y,6.8,lite(c,-.25)),disc(x-.6,y-.8,5.6,c),disc(x-2.2,y-2.6,2,WHITE,.9),...wake(x,y,t,c,18,4,5)]},
 bounce:({x0,x1,c,t})=>{const q=cl(t/.8),hit=t<.8?null:(t-.8)/.2;if(hit!=null)return boom(x1,FLOOR-6,hit,c,.85);const at=k=>[mix(x0,x1,k),FLOOR-5-Math.abs(Math.sin(k*Math.PI*3))*(27-k*12)],[x,y]=at(q),low=1-Math.min(1,(FLOOR-5-y)/6);return[...rune(x1,16,c,q,.4,t),disc(x,FLOOR+2,8,'#000000',.32,2.6),ribbon(Array.from({length:8},(_,i)=>at(Math.max(0,q-i*.03))),9,.3,c,.45),glow(x,y,14,c,.6),disc(x,y+low,6.8+low*1.6,c,1,6.8-low*2),disc(x-2,y-2.2+low,2,WHITE,.9),...low>.2?[oval(x,FLOOR,8+8*low,lite(c,.4),1.6,low*.8,3)]:[]]},
 star:({x1,c,t})=>{const q=cl(t/.72),hit=t<.72?null:(t-.72)/.28;if(hit!=null)return boom(x1,FLOOR-6,hit,c);const k=q*q,x=x1+30-29*k,y=-6+48*k;return[...rune(x1,21,c,q,.35+.45*q,t),ribbon([[x,y],[x+17,y-28]],15,.4,c,.35),ribbon([[x,y],[x+12,y-20]],8,.4,lite(c,.5),.7),glow(x,y,17,c,.8),spiky(x,y,5,4.4,10.5,-q*7,lite(c,.35)),spiky(x,y,5,2.2,5.4,-q*7,WHITE),...[0,1,2,3].map(i=>{const u=(t*5+i/4)%1;return bit(c,x+u*16+rnd(i)*4,y-u*24,2.4*(1-u),u*5,1-u)})]},
 rain:({x1,c,t})=>{const on=cl(t*6)*cl((1-t)*6);return[...rune(x1,25,c,.9,on*.85,t),...Array.from({length:10},(_,i)=>{const q=(t*3.4+i*.37)%1,X=x1+[-19,6,-9,17,-2,12,-14,1,20,-5][i],Z=mix(-10,FLOOR,q);return q<.86?ribbon([[X,Z],[X+3,Z-15]],3.6,.3,i%3?c:lite(c,.5),on):oval(X,FLOOR+(i%3)*2-2,(q-.86)*45,lite(c,.4),1.5,on*(1-q)*7,(q-.86)*15)})]},
 wall:({x0,x1,c,t})=>slab(mix(x0,x1,.55),ease(t*3)*(1-cl(t*4-3)),c,t),
 mines:({x1,c,t})=>[-20,-7,7,20].flatMap((d,i)=>{const on=cl(t*8-i),hit=t<.7?null:cl((t-.7)/.3),X=x1+d,V=FLOOR+(i%2)*4-3;return hit==null?on<=0?[]:[glow(X,V,8,c,.6*on*wave01(t,6)),poly([[X-5*on,V],[X-2,V-5*on],[X+3,V-4*on],[X+5*on,V],[X+2,V+2.5],[X-3,V+2.5]],c,on),poly([[X-5*on,V],[X-2,V-5*on],[X+1,V-.5]],lite(c,.5),on)]:burst(X,V-3,hit,c)}),
 keg:({x1,c,t})=>{const x=x1+30,hit=t<.7?null:(t-.7)/.3;if(hit!=null)return boom(x,FLOOR-7,hit,c,1.2);const w=8+.6*Math.sin(t*60)*cl(t*3-1);return[disc(x,FLOOR+4,11,'#000000',.35,3),poly([[x-w+1.5,FLOOR-16],[x+w-1.5,FLOOR-16],[x+w+1,FLOOR-6],[x+w-1.5,FLOOR+3],[x-w+1.5,FLOOR+3],[x-w-1,FLOOR-6]],lite(c,-.35)),poly([[x-w+1.5,FLOOR-16],[x-2,FLOOR-16],[x-2.6,FLOOR+3],[x-w+1.5,FLOOR+3],[x-w-1,FLOOR-6]],c),line([[x-w,FLOOR-12],[x+w,FLOOR-12]],2,'#3a2a20'),line([[x-w,FLOOR-1],[x+w,FLOOR-1]],2,'#3a2a20'),line([[x+2,FLOOR-16],[x+5,FLOOR-21]],1.6,'#d8c7a8'),glow(x+5,FLOOR-22,8,TINT.fire,.9),spiky(x+5,FLOOR-22,5,1.5,3.5+2*wave01(t,9),t*30,WHITE)]},
};
// How they cross the lane: where they are at t, and what trails them. From a to b.
const line0=(a,b,t)=>mix(a,b,ease(t));
const dust=(x,t,c)=>t<=0||t>=1?[]:[0,1,2].map(i=>{const u=cl(t*1.4-i*.12);return glow(x+u*(8+i*7),FLOOR+3-u*5,3+7*u,lite(c,.3),.45*(1-u)*cl(t*8),2+4*u)});
const speed=(x,a,c,t)=>t<=0||t>=1?[]:[[-12,.7],[-4,1],[4,.85],[12,.6]].map(([d,k])=>ribbon([[x+R-6,Y+d],[Math.min(a+R,x+R+46*k),Y+d]],5.5*k,.3,d==-4?lite(c,.5):c,.8*k*Math.sin(t*Math.PI)**.5));
const MOVE={
 dash:(a,b,t,c)=>{const x=line0(a,b,t);return{x,y:Y,m:[...speed(x,a,c,t),...dust(a,t,c)]}},
 charge:(a,b,t,c)=>{const x=line0(a,b,t);return{x,y:Y,m:[...speed(x,a,c,t),...dust(a,t,c),...t>0&&t<1?[glow(x-R,Y,17,c,.7,24),moon(x+2,Y,R+13,R+7,1.15,8,c,.9),moon(x+2,Y,R+13,R+6,.8,3,WHITE,.8)]:[]],bang:1}},
 leap:(a,b,t,c)=>{const q=k=>[line0(a,b,k),Y-Math.sin(cl(k)*Math.PI)*22],[x,y]=q(t);return{x,y,m:t>0&&t<1?[ribbon(Array.from({length:10},(_,i)=>q(Math.max(0,t-i*.055))),20,1,c,.3),ribbon(Array.from({length:8},(_,i)=>q(Math.max(0,t-i*.05))),7,.5,lite(c,.45),.7),...dust(a,t,c),disc(x,FLOOR+4,14,'#000000',.35,4)]:[],bang:1}},
 blink:(a,b,t,c)=>{const gone=t>.3&&t<.7,x=t<.5?a:b,s=t<.3?1-t/.3*.6:t>.7?.4+(t-.7)/.3*.6:0,u=cl(t/.5),v=cl((t-.5)/.5);return{x,y:Y,s:gone?.01:s,m:t>0&&t<1?[...t<.5?[...gather(a,Y,u,c),lens(a,Y,46*u,5*(1-u)+1,WHITE,u,Math.PI/2)]:[lens(b,Y,50*(1-v),7*(1-v),WHITE,1-v,Math.PI/2),...burst(b,Y,v,c)],...[0,1,2,3,4].map(i=>{const k=cl(t*1.5-i*.1);return bit(c,mix(a,b,k),Y+Math.sin(k*7+i)*9,2.4,k*8,Math.sin(k*Math.PI)*.9)})]:[]}},
 roll:(a,b,t,c)=>{const x=line0(a,b,t);return{x,y:Y,m:[...speed(x,a,c,t),...dust(a,t,c),...t>0&&t<1?[glow(x,Y,R+15,c,.5),spiky(x,Y,9,R+3,R+10,-t*13,c),...[0,1].map(i=>sweep(x,Y,R+9,R+9,-t*13+i*Math.PI+1.6,-t*13+i*Math.PI,4,lite(c,.5),.8))]:[]],bang:1}},
 swing:(a,b,t,c)=>{const x=line0(a,b,t),y=Y-Math.sin(cl(t)*Math.PI)*12,h=(a+b)/2-6;return{x,y,m:t>0&&t<1?[...speed(x,a,c,t).slice(1,3),line([[x,y],[h,-6]],2.6,lite(c,-.2)),line([[x-.6,y],[h-.6,-6]],1,lite(c,.6)),glow(h,-4,8,c,.8),spiky(h,-4,4,2,5.5,.4,lite(c,.4))]:[]}},
};
// What surrounds them while it's on. on is how strong (0 to 1), p the loop; turns are whole, so it starts over smoothly.
const SELF={
 shield:({x,c,on,p})=>[glow(x,Y,R+15,c,.55*on),disc(x,Y,R+5,c,.16*on),oval(x,Y,R+4.5+wave01(p,3),c,3,on),...[0,1].map(i=>sweep(x,Y,R+4.5,R+4.5,p*TAU*2+i*Math.PI,p*TAU*2+i*Math.PI+1.5,4,WHITE,.85*on)),...[0,1,2,3,4,5].map(i=>{const g=-p*TAU+i*TAU/6;return poly(put([[0,-2.6],[2.2,0],[0,2.6],[-2.2,0]],x+Math.cos(g)*(R+4.5),Y+Math.sin(g)*(R+4.5),1,g),lite(c,.5),on)})],
 thorns:({x,c,on,p})=>[glow(x,Y,R+15,c,.4*on),...Array.from({length:12},(_,i)=>{const g=i*TAU/12+p*TAU,r=R+3,q=R+10+2*wave01(p,6);return poly([[x+Math.cos(g-.17)*r,Y+Math.sin(g-.17)*r],[x+Math.cos(g+.06)*q,Y+Math.sin(g+.06)*q],[x+Math.cos(g+.17)*r,Y+Math.sin(g+.17)*r]],i%2?c:lite(c,.35),on)}),oval(x,Y,R+3.5,c,3,on)],
 spin:({x,c,on,p})=>[glow(x,Y,R+18,c,.45*on),...[0,1].flatMap(i=>{const g=-p*TAU*5+i*Math.PI;return[sweep(x,Y,R+10,R+4,g+2.9,g,11,c,.35*on),sweep(x,Y,R+10,R+4,g+2,g,6.5,c,on),sweep(x,Y,R+11,R+5,g+1.1,g,2.4,WHITE,.95*on)]})],
 aura:({x,c,on,p})=>[glow(x,Y+3,R+20,c,.45*on,R+10),...[0,1].map(i=>{const q=(p*3+i/2)%1;return oval(x,Y+2,R+4+28*q,c,4*(1-q)+.6,on*(1-q)*.95,R*.9+4+14*q)}),...[0,1,2,3,4,5].map(i=>{const u=(p*3+i/6)%1,g=i*2.4;return bit(c,x+Math.cos(g)*(R+7),FLOOR+4-u*38,2.7*(1-u*.5),u*5+i,on*Math.sin(u*Math.PI))})],
 ready:({x,c,on,p})=>[glow(x,Y,R+13,c,.5*on*(.5+.5*wave01(p,4))),oval(x,Y,R+4,c,2.2,on*(.5+.5*wave01(p,4))),...[0,1,2].flatMap(i=>{const g=p*TAU*3+i*TAU/3;return[sweep(x,Y,R+7,R+5,g-1.3,g,4.6,c,.75*on),disc(x+Math.cos(g)*(R+7),Y+Math.sin(g)*(R+5),2.8,lite(c,.6),on)]})],
 mist:({x,c,on,p})=>[0,1,2,3,4,5,6,7].map(i=>glow(x-28+i*8+Math.sin(p*TAU+i*2)*3.5,Y+[8,-9,10,-14,9,-10,8,-3][i]+Math.cos(p*TAU*2+i)*1.6,15+(i%3)*3,i%2?c:lite(c,.25),.62*Math.min(1.4,on))),
 daze:({me,c,on,p})=>[disc(me.x,me.y,R,'#000000',.5*on),...[0,1,2].map(i=>{const g=p*TAU*3+i*TAU/3;return spiky(me.x+Math.cos(g)*15,me.y-R+Math.sin(g)*4,5,1.8,4.4,g,c,on)})],
};
const FLAME=[[0,-9],[3.4,-4],[2.8,-2.4],[5,0],[4.4,4],[0,6.4],[-4.4,4],[-5,-.4],[-2.4,-3]],ZAP=[[3,-8.5],[-4.4,.8],[-.6,.8],[-3,8.5],[4.4,-1.6],[.6,-1.6]];
// Marks that add up, drawn above whoever has them.
const pip={
 drop:(x,y,c,a)=>[glow(x,y,9,c,.5*a),poly(put(DROP,x,y-1,6.6),c,a),disc(x-1.6,y+1.4,1.4,WHITE,.7*a)],
 flame:(x,y,c,a)=>[glow(x,y,10,c,.6*a),poly(put(FLAME,x,y),c,a),poly(put(FLAME,x,y+2,.5),lite(c,.7),a)],
 snow:(x,y,c,a)=>[glow(x,y,9,c,.5*a),...[0,1,2].map(i=>line(arc(x,y,6.4,6.4,i*TAU/6,i*TAU/6+Math.PI,1),2,c,a)),disc(x,y,2,WHITE,a)],
 spark:(x,y,c,a)=>[glow(x,y,9,c,.5*a),poly(put(ZAP,x,y,.95),lite(c,.2),a)],
 mark:(x,y,c,a)=>[glow(x,y,9,c,.5*a),oval(x,y,5.2,c,2.2,a),spiky(x,y,4,1.2,3.6,0,lite(c,.5),a)],
 bomb:(x,y,c,a)=>[glow(x+6,y-8,8,TINT.fire,.8*a),disc(x,y+1,6.4,lite(c,-.45),a),disc(x-.6,y+.4,5.2,c,a),disc(x-2.2,y-1.4,1.5,WHITE,.8*a),line([[x+3,y-4],[x+6,y-8]],2,'#d8c7a8',a),spiky(x+6.5,y-8.5,5,1.4,4,1,WHITE,a)],
};
const CLOSE=new Set(['circle','spikes','cage','lob','bounce','star','rain','mines','keg','wall','cone','scythe','wave','tornado','roll','pair']);

const wings=(x,y,c,on,p)=>[-1,1].flatMap(d=>{const f=5*wave01(p,6),X=x+d*(R-3);return[poly([[X,y+6],[X+d*9,y-9+f],[X+d*20,y-15+f],[X+d*16,y-5+f],[X+d*18,y+f],[X+d*10,y+3],[X+d*6,y+9]],c,.9*on),line([[X+d*2,y+3],[X+d*18,y-13+f]],1.6,lite(c,.6),on)]});
const puddle=(x,c,on,p)=>[glow(x,FLOOR,36,c,.6*on,15),disc(x,FLOOR,26,lite(c,-.35),.9*on,9),disc(x,FLOOR-.8,23,c,.9*on,7),oval(x-4,FLOOR-2,9+4*wave01(p,4),lite(c,.5),1.6,.7*on,2.6),...[0,1,2,3].map(i=>{const u=(p*4+i/4)%1;return disc(x-15+i*10,FLOOR-u*9,2.6*(1-u*.4),lite(c,.25),on*Math.sin(u*Math.PI))})];
function cast(kind,q,x0,x1,c,y){                                     // One use of something that comes at you.
 if(q==null)return[];
 // The first moment is the wind-up; it still arrives on time.
 const G=.16,E=REACH[kind]?.5:SPOT[kind]?.66:1,up=q<G,r=up?0:q<E?(q-G)/(E-G)*E:q,lit=kind=='beam'?[]:up?gather(x0,Y,q/G,c):r<.16?flash(x0,Y,r/.16,c):[];
 if(up&&!SPOT[kind]&&kind!='beam')return lit;
 if(SHOT[kind]){const x=mix(x0,x1,Math.pow(r,1.12));room=Math.abs(x0-x)+3;const m=SHOT[kind]({x,y,c,t:r});room=99;return[...lit,...m.map(m=>({...m,a:m.a*cl(r*7)*cl((1-r)*12)}))]}
 if(REACH[kind]){const t=kind=='beam'?q:r,o=t<.5?1-(1-t/.5)**3:1-ease((t-.55)/.45);return[...lit,...REACH[kind]({x0,x1,x:mix(x0,x1,o),y,c,t})]}
 return SPOT[kind]?[...lit,...SPOT[kind]({x0,x1,c,t:['lob','bounce'].includes(kind)?r:q})]:[];
}
const attack=(p,a,b,x0,x1)=>{const q=span(p,a,b);if(q==null)return[];const x=mix(x0,x1,q),d=x1>x0?1:-1;return[ribbon([[x,Y],[x-d*22,Y]],4.5,.3,'#ffe9b8',.6),lens(x,Y,13,5,WHITE,1,d>0?Math.PI:0)]};
const hurt=(x,p,at)=>{const t=span(p,at,at+.12);return t==null?[]:[disc(x,Y,R,BAD,.45*(1-t)),glow(x,Y,R+10,BAD,.6*(1-t)),...burst(x+8,Y-4,t,BAD)]};

function marks(spec,p){
 const[story,kind,tint,...more]=spec.split(' '),c=TINT[tint]||BAD,out=[];
 const foe=(x=FOE,y=Y,o)=>tok('foe',x,y,{edge:BAD,glow:1,...o}),me=(x,y,act,glow,o)=>tok('me',x,y,{edge:act=='in'?GOOD:BAD,glow,...o});
 // You walk up to them, hit once and step back for the next round.
 const goIn=(from,to,y=Y)=>{const g=keys(p,[.44,0],[.57,1],[.88,1],[1,0]);return{x:mix(from,to,g),y,g}};
 const leave=(from,to,at=.44)=>{const g=keys(p,[at,0],[at+.16,1],[.9,1],[1,0]);return{x:mix(from,to,g),g}};
 const slap=(x)=>burst(x,Y-2,span(p,.56,.70),WHITE);

 if(story=='miss'||story=='take'){
  if(MOVE[kind])return used(true);
  const q=span(p,.10,.40);
  if(story=='take'){const m=goIn(56,114);return[foe(),...cast(kind,q,128,72,c,Y),me(m.x,Y,'in',m.g),...hurt(m.x,p,.37),...slap(134)]}
  if(CLOSE.has(kind)){                                               // Too wide to hop over: it falls short.
   const back=keys(p,[.08,0],[.22,-34],[.44,-34],[.57,54],[.88,54],[1,0]),g=keys(p,[.44,0],[.57,1],[.88,1],[1,0]);
   const end=SPOT[kind]?64:kind=='cone'||kind=='scythe'?54:50;
   return[...cast(kind,q,128,end,c,Y),foe(),me(60+back,Y,'in',g),...slap(134)];
  }
  const y=Y+keys(p,[.08,0],[.20,-23],[.40,-23],[.54,0]),m=goIn(60,114);
  return[foe(),...cast(kind,q,128,kind=='beam'?0:12,c,Y+6),me(m.x,y,'in',m.g),...slap(134)];
 }
 function used(hop){                                                 // They come to you, and now they can't leave.
  const t=cl((p-.10)/.18),home=keys(p,[.9,0],[1,1]),f=MOVE[kind](FOE,106,t,c),fx=mix(f.x,FOE,home);
  const m=keys(p,[.44,0],[.55,1],[.88,1],[1,0]),y=hop?Y+keys(p,[.08,0],[.18,-23],[.34,-23],[.44,0]):Y;
  return[...f.m,...f.bang?burst(84,Y+8,span(p,.28,.40),c):[],foe(fx,f.y,{s:f.s??1}),me(mix(46,70,m),y,'in',m),...hop?[]:hurt(46,p,.27),...slap(88)];
 }
 if(story=='used'){
  if(kind=='recoil'){                                                // They jump away, and that was their way out.
   const x=keys(p,[.10,112],[.28,FOE],[.9,FOE],[1,112]),q=span(p,.10,.32),m=goIn(48,114);
   return[...q==null?[]:[...speed(x,112,c,0),...[-9,0,9].map(d=>ribbon([[x-R-2,Y+d],[x-R-30,Y+d]],4.5,.3,c,1-q)),...flash(98,Y,cl(q*2.5),c),...SHOT.bolt({x:mix(94,58,q),y:Y,c,t:q}).map(m=>({...m,a:m.a*(1-q)}))],foe(x),me(m.x,Y,'in',m.g),...slap(134)];
  }
  return used(false);
 }
 if(story=='over'){
  const on=keys(p,[0,1],[.38,1],[.46,0],[.93,0],[1,1]),m=goIn(54,114),pop=burst(FOE,Y,span(p,.40,.52),c);
  if(kind=='fly'||kind=='pool'){                                     // Out of reach, then back on the ground.
   const up=kind=='fly',y=up?Y-20*on:Y;
   return[...up?[disc(FOE,FLOOR+4,16-4*on,'#000000',.4,4),...wings(FOE,y,c,on,p)]:puddle(FOE,c,on,p),foe(FOE,y,{a:up?1:1-.9*on}),me(m.x,Y,'in',m.g),...pop,...slap(134)];
  }
  if(kind=='back'){                                                  // Snaps back to the body they left.
   const x=keys(p,[0,104],[.20,104],[.34,FOE],[.92,FOE],[1,104]);
   return[foe(FOE,Y,{a:.35}),line([[x,Y],[FOE,Y]],2.5,c,x<FOE-2?.8:0),foe(x),me(goIn(50,114).x,Y,'in',m.g),...slap(134)];
  }
  if(kind=='grow')return[...on>0?SELF.aura({x:FOE,c,on:on*.7,p}):[],foe(FOE,Y,{s:1+.22*on}),me(m.x,Y,'in',m.g),...pop,...slap(134)];
  if(kind=='wall')return[foe(),...slab(112,on,c,p),...on>.5?attack(p,.06,.20,78,104):[],...burst(106,Y,span(p,.20,.30),c),me(m.x,Y,'in',m.g),...slap(134)];
  const you=me(m.x,Y,'in',m.g);
  return kind=='daze'?[foe(),you,...SELF.daze({me:you,c,on,p}),...slap(134)]:[...SELF[kind]({x:FOE,c,on,p}),foe(),you,...pop,...slap(134)];
 }
 if(story=='stack'){
  const n=+kind,form=more[0]||'mark',onFoe=more[1]=='foe',m=leave(104,38,.48);
  out.push(foe(),me(m.x,Y,'out',m.g));
  for(let i=0;i<n;i++){
   const at=.06+.36/n*i,a=keys(p,[at,.14],[at+.03,1],[.92,1],[1,.14]),big=1+.0*i,x=(onFoe?FOE:m.x)+(i-(n-1)/2)*15;
   out.push(...pip[form](x,9,c,a*big));
   const t=span(p,at-.05,at+.04);if(t!=null&&at>0)out.push(...onFoe?attack(p,at-.05,at+.03,132,118):[line([[130,Y-10+i*8],[mix(130,118,t),Y-10+i*8]],3.5,c,1-t*.4)]);
   if(!onFoe)out.push(...hurt(m.x,p,at));
  }
  return out;
 }
 if(story=='bar'||story=='barin'){                                   // Fills up, and then it counts.
  const most=+kind/100,full=keys(p,[0,.08],[.40,most],[.92,most],[1,.08]),hot=keys(p,[.36,0],[.42,1],[.92,1],[1,0]),into=story=='barin',m=into?goIn(54,114):leave(104,38);
  return[...hot>0?SELF.aura({x:FOE,c,on:hot*.8,p}):[],foe(FOE,Y,{s:1+.08*hot}),me(m.x,Y,into?'in':'out',m.g),line([[FOE-23,8],[FOE+23,8]],8,'#3a3f48'),line([[FOE-23,8],[FOE-23+46*full,8]],8,c),...most<1?[line([[FOE-23+46*most,3],[FOE-23+46*most,13]],2,WHITE,.8)]:[],...into?slap(134):[]];
 }
 // up: it reaches you if you stay, and doesn't once you've left.
 if(MOVE[kind]){
  const f=MOVE[kind](FOE,108,cl((p-.10)/.18),c),x=mix(f.x,FOE,keys(p,[.72,0],[.92,1])),m=leave(70,24,.40);
  return[...f.m,foe(x,f.y,{s:f.s??1}),me(m.x,Y,'out',m.g),...hurt(70,p,.27)];
 }
 const m=leave(104,38),two=(x1,x2,y=Y)=>[...cast(kind,span(p,.08,.32),128,x1,c,y),...cast(kind,span(p,.62,.88),128,x2,c,y)];
 if(kind=='hide'||kind=='smoke'){                                    // Gone, then next to you.
  const a=keys(p,[0,1],[.06,1],[.16,.12],[.30,.12],[.36,1],[1,1]),x=p<.30?FOE:mix(108,FOE,keys(p,[.74,0],[.94,1])),l=leave(70,24,.42);
  const puff=(x,t)=>t==null?[]:[0,1,2,3,4].map(i=>glow(x-16+i*8,Y+[4,-7,6,-5,5][i]-8*t,14+11*t,c,.9*(1-t)));
  return[foe(x,Y,{a}),...a<.5?[oval(x,Y,R,c,2,.8)]:[],...kind=='smoke'?SELF.mist({x:FOE-8,c,on:keys(p,[.04,0],[.12,1],[.9,1],[1,0]),p}):[...puff(FOE,span(p,.06,.26)),...puff(108,span(p,.30,.46))],me(l.x,Y,'out',l.g),...hurt(70,p,.38)];
 }
 if(kind=='clone'){
  const x=FOE-keys(p,[.10,0],[.26,44],[.9,44],[1,0]),l=leave(66,24,.42);
  return[foe(FOE,Y,{a:.45}),...speed(x,FOE,c,span(p,.10,.26)??0),oval(x,Y,R+3,c,2.5,x<FOE-2?.9:0),foe(x),me(l.x,Y,'out',l.g),...hurt(66,p,.30)];
 }
 if(kind=='grow'){const on=keys(p,[.06,0],[.22,1],[.92,1],[1,0]);return[...SELF.aura({x:FOE,c,on,p}),foe(FOE-4*on,Y-2*on,{s:1+.28*on}),me(m.x,Y,'out',m.g),...hurt(104,p,.30)]}
 if(kind=='fly'){const on=keys(p,[0,0],[.14,1],[.9,1],[1,0]),y=Y-18*on;return[disc(FOE,FLOOR+4,16-4*on,'#000000',.4,4),...wings(FOE,y,c,on,p),foe(FOE,y),...attack(p,.16,.30,124,134),me(m.x,Y,'out',m.g)]}
 if(kind=='strike'){                                                 // The next hit is the one that hurts.
  const lunge=keys(p,[.18,0],[.26,-16],[.36,0]),on=keys(p,[0,1],[.24,1],[.30,0],[.6,0],[.72,1],[1,1]),t=span(p,.22,.36);
  return[...SELF.ready({x:FOE+lunge,c,on,p}),foe(FOE+lunge),me(m.x+keys(p,[.25,0],[.31,-7],[.42,0]),Y,'out',m.g),...t==null?[]:[sweep(114,Y,24,25,TAU*(.22+.3*t),TAU*(.48+.3*t),12*(1-t)+1,c,1-t),sweep(114,Y,25,26,TAU*(.32+.3*t),TAU*(.48+.3*t),4*(1-t)+.5,WHITE,1-t)],...hurt(m.x,p,.26)];
 }
 if(kind=='drain'){const on=keys(p,[.04,0],[.12,1],[.44,1],[.56,0]);const P=Array.from({length:15},(_,i)=>[mix(m.x,FOE,i/14),Y+Math.sin(i*1.1+p*TAU*4)*4]);return[glow(m.x,Y,R+10,c,.5*on),ribbon(P,5,13,c,.3*on),ribbon(P,2,5.5,c,.9*on),...[0,1,2,3,4].map(i=>{const q=(p*5+i/5)%1;return bit(c,mix(m.x+R,FOE-R,q),Y+Math.sin(q*9+i)*5,3,q*6,on)}),foe(FOE,Y,{s:1+.1*on}),me(m.x,Y,'out',m.g),...hurt(104,p,.10),...hurt(104,p,.28)]}
 if(pip[kind]){const t=p*8%1,go=span(p,.72,.86);return[foe(),me(m.x,Y,'out',m.g),...go==null&&p<.72?pip[kind](m.x,8,c,.6+.4*wave01(t)):[],...go==null?[]:burst(m.x,12,go,c)]}
 if(SELF[kind]){
  const block=['shield','mist','thorns'].includes(kind),hit=span(p,.24,.36);
  return[...SELF[kind]({x:FOE,c,on:1,p}),foe(),...block?[...attack(p,.10,.24,126,FOE-R-8<126?131:126),...burst(125,Y-6,hit,c)]:hurt(m.x,p,.22),me(m.x,Y,'out',m.g)];
 }
 if(SPOT[kind])return[...two(104,104),foe(),me(m.x,Y,'out',m.g),...hurt(m.x,p,.28)];
 return[...kind=='beam'?two(104,76):two(116,72),foe(),me(m.x,Y,'out',m.g),...hurt(m.x,p,.30)];
}
if(typeof module!='undefined')module.exports={marks,TINT,SHOT,REACH,SPOT,MOVE,SELF,pip,W,H,R};
