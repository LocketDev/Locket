// Who's stronger at each level, as a light between the champions. The numbers are the app's own (src/advice/power.rs); only the drawing is new.
// CURVE.of(me, foe, edge) gives the numbers, and CURVE.light draws them.
const CURVE=(()=>{
 const UP='#6fd08c',DOWN='#ff7b6b',EVEN='#8b9197',CHIP='#dfe2e5',INK='#141517',PAGE='#101214',cl=(x,a=0,b=1)=>Math.max(a,Math.min(b,x)),level=i=>1+i/2;
 const at=j=>j[0]=='L'?+j.slice(1):[9,12.5,15.5][j[1]-1],read=n=>({parts:POWER[n][0].split(' ').map(Number),jumps:POWER[n][1].split(',')});
 const strength=(p,l)=>{const e=(a,b)=>{const t=cl((l-a)/(b-a));return t*t*(3-2*t)},[a,b,c]=p.parts;return a+(b-a)*e(3,10)+(c-b)*e(10,17)+p.jumps.reduce((s,j)=>{const x=l-at(j);return s+(x<0?.7*Math.max(0,1+x):.7*Math.exp(-x/3))},0)};
 const N=[...Array(35).keys()];
 let mean;const middling=()=>mean??=(all=>N.map(i=>all.reduce((t,p)=>t+strength(p,level(i)),0)/all.length))(Object.keys(POWER).map(read));
 function sides(c){let a=[];c.forEach((v,i)=>{if(Math.abs(v)<=.3)return;const l=a.at(-1);l&&l[0]==v>0?l[2]=i:a.push([v>0,i,i])});a=a.filter(s=>s[2]-s[1]>=3);return a.reduce((o,s)=>{const l=o.at(-1);l&&l[0]==s[0]?l[2]=s[2]:o.push([...s]);return o},[])}
 // The app's sentence, and the level in it.
 function say(c){const s=sides(c),L=i=>Math.sign(level(i))*Math.round(level(i)),[x,y,z]=s;
  if(!x)return['Even all game'];if(s.length==1&&x[1]<=6&&x[2]>=28)return[x[0]?"You're stronger all game":"They're stronger all game"];
  const mid=(s.length==1&&x)||(s.length>=3&&y),t=mid&&mid[1]>4&&mid[2]<30?mid:null;
  if(t)return[(t[0]?'Your time: level ':'Careful from level ')+L(t[1])+' to '+L(t[2]),L(t[1]),L(t[2])];
  if(s.length==1){if(x[1]>4)return x[0]?['You take over at level '+L(x[1]),L(x[1])]:['Win before level '+L(x[1]),L(x[1])];return x[0]?['Win before level '+L(x[2]+1),L(x[2]+1)]:['Play safe until level '+L(x[2]+1),L(x[2]+1)]}
  return[(x[0]?'Win before level ':'Play safe until level ')+L(y[1]),L(y[1])]}
 function of(me,foe,edge=.0093){const a=read(me),b=foe=='Average'?{jumps:[]}:read(foe),them=i=>foe=='Average'?middling()[i]:strength(b,level(i)),raw=N.map(i=>strength(a,level(i))-them(i)+cl(edge*45,-1.6,1.6)*(1-(level(i)-1)/26)),v=N.map(i=>(raw[Math.max(0,i-1)]+2*raw[i]+raw[Math.min(34,i+1)])/4);
  // What's drawn follows the stretches the sentence is made from: one of you ahead, or even. It has no wiggles: nobody plays half a level differently.
  const parts=sides(v),flat=N.map(i=>{const p=parts.find(p=>i>=p[1]&&i<=p[2]);return!p?0:p[0]?Math.max(.5,v[i]):Math.min(-.5,v[i])}),w=[-5,-4,-3,-2,-1,0,1,2,3,4,5].map(d=>[d,Math.exp(-d*d/9)]),soft=N.map(i=>{let s=0,n=0;for(const[d,k]of w){const j=cl(i+d,0,34);s+=flat[j]*k;n+=k}return s/n});
  const[words,...turns]=say(v);return{v,soft,parts,say:words,turns,mine:a.jumps,theirs:b.jumps}}
 const val=(s,l)=>{const i=cl((l-1)*2,0,34),f=Math.floor(i);return s[f]+(s[Math.min(34,f+1)]-s[f])*(i-f)};
 const places=c=>c.turns.map(t=>({level:t,x:t}));
 const text=(x,y,t,{k='middle',z=11,c='#9aa0a6',w=500}={})=>`<text x="${x}" y="${y}" text-anchor="${k}" font-size="${z}" font-weight="${w}" fill="${c}">${t}</text>`;
 const chip=(x,y,t,r=10,own=true)=>`<circle cx="${x}" cy="${y}" r="${r}" fill="${own?CHIP:PAGE}" ${own?'':`stroke="${DOWN}" stroke-width="1.75"`}/>`+text(x,y+r*.4,t,{z:r*1.18,c:own?INK:'#ffb3a8',w:600});
 let id=0;const smooth=pts=>{let d='M'+pts[0].map(n=>n.toFixed(1));for(let i=0;i<pts.length-1;i++){const p=pts[Math.max(0,i-1)],a=pts[i],b=pts[i+1],q=pts[Math.min(pts.length-1,i+2)];d+=`C${[a[0]+(b[0]-p[0])/6,a[1]+(b[1]-p[1])/6,b[0]-(q[0]-a[0])/6,b[1]-(q[1]-a[1])/6,b[0],b[1]].map(n=>n.toFixed(1))}`}return d};
 // Colour of who's ahead, grey while it's even, changing softly.
 const tide=(c,X,w,n)=>{const s=[],go=(l,k)=>s.push([cl(X(l)/w),k]);let was=1;for(const[u,a,b]of c.parts){const k=u?UP:DOWN,A=level(a),B=level(b);if(A-was>1.2){go(was+.5,EVEN);go(A-.5,EVEN)}go(A,k);go(B,k);was=B}if(!c.parts.length||18-was>1.2)go(was+.5,EVEN);return`<linearGradient id="${n}" gradientUnits="userSpaceOnUse" x1="0" x2="${w}" y1="0" y2="0">${s.map(([o,k])=>`<stop offset="${o.toFixed(3)}" stop-color="${k}"/>`).join('')}</linearGradient>`};

 // Light between the two champions, high where you win and low where they do. It has no axis; the only mark is where it turns.
 function light(c,w,h,{bare}={}){const e=bare?0:34,W=w+2*e,most=Math.max(1.3,...c.soft.map(Math.abs)),mid=h/2,A=h/2-(bare?2:4),X=l=>(l-1)/17*W,Y=v=>mid-A*Math.sign(v)*Math.pow(Math.abs(v)/most,.8),n='l'+id++,pts=N.filter(i=>i%2==0).map(i=>[X(level(i)),Y(c.soft[i])]),d=smooth(pts);
  let o=`<svg width="${W}" height="${h}" style="left:${-e}px;overflow:visible"><defs>${tide(c,X,W,n+'c')}<linearGradient id="${n}v" gradientUnits="userSpaceOnUse" x2="0" y2="${h}"><stop stop-color="#fff" stop-opacity=".85"/><stop offset=".5" stop-color="#fff" stop-opacity=".1"/><stop offset="1" stop-color="#fff" stop-opacity=".85"/></linearGradient><linearGradient id="${n}h"><stop stop-color="#fff" stop-opacity="${bare?1:0}"/><stop offset=".13" stop-color="#fff"/><stop offset=".87" stop-color="#fff"/><stop offset="1" stop-color="#fff" stop-opacity="${bare?1:0}"/></linearGradient><mask id="${n}m" maskUnits="userSpaceOnUse" x="0" y="-4" width="${W}" height="${h+8}"><rect y="-4" width="${W}" height="${h+8}" fill="url(#${n}h)"/></mask><mask id="${n}f" maskUnits="userSpaceOnUse" x="0" y="0" width="${W}" height="${h}"><rect width="${W}" height="${h}" fill="url(#${n}v)"/></mask></defs>
   <g mask="url(#${n}m)"><path d="${d}L${W},${mid}L0,${mid}Z" fill="url(#${n}c)" mask="url(#${n}f)"/><path d="${d}" fill="none" stroke="url(#${n}c)" stroke-width="${bare?2:3}" stroke-linecap="round"/></g>`;
  if(!bare)for(const p of places(c)){const y=Y(val(c.soft,p.x));o+=chip(X(p.x),y,p.level,13)}return o+'</svg>'}

 return{of,light}})();
if(typeof module!='undefined')module.exports=CURVE;
