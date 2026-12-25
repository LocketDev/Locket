// Turns Riot's ability clips into short loops: finds the moment of the cast, crops to it, and saves it small.
// node tools/clips/make.js <out folder> <champion id>:<keys> ...  A 2 after a key is the champion's other form, a ! takes the busiest moment and not the first cast.   Needs ffmpeg. Meant for GitHub's machines (.github/workflows/clips.yml).
const fs=require('fs'),path=require('path'),{spawnSync}=require('child_process');
const [out,...want]=process.argv.slice(2),W=264,H=180,FPS=12,LONG=26,SRC='https://d28xe8vt774jo5.cloudfront.net/champion-abilities/';
const ff=(args,opt={})=>{const r=spawnSync('ffmpeg',['-v','error','-y',...args],{maxBuffer:1<<30,...opt});if(r.status)throw Error('ffmpeg: '+String(r.stderr).slice(0,400));return r.stdout};
// What moves, frame by frame: grey difference in a coarse grid, without the hum of water and grass that never stops.
function motion(file){
 const raw=ff(['-i',file,'-vf',`fps=${FPS},scale=${W}:${H},format=gray`,'-f','rawvideo','-']),n=Math.floor(raw.length/(W*H)),C=12,cols=W/C,rows=H/C,g=[];
 for(let f=1;f<n;f++){const c=new Float32Array(cols*rows);for(let y=0;y<H;y++)for(let x=0;x<W;x++){const d=Math.abs(raw[f*W*H+y*W+x]-raw[(f-1)*W*H+y*W+x]);if(d>9)c[(y/C|0)*cols+(x/C|0)]+=d}g.push(c)}
 for(let i=0;i<cols*rows;i++){const s=g.map(c=>c[i]).sort((a,b)=>a-b),hum=s[s.length*.4|0]||0;for(const c of g)c[i]=Math.max(0,c[i]-hum*1.5)}
 return{n,g,cols,rows,C};
}
function moment({n,g,cols,rows,C},busiest){
 const e=g.map(c=>c.reduce((a,b)=>a+b,0)),len=Math.min(LONG,n-1),sum=s=>e.slice(s,s+len).reduce((a,b)=>a+b,0);
 let best=0;for(let s=0;s+len<=e.length;s++)if(sum(s)>sum(best)*1.02)best=s;
 // The first cast is the first real burst of movement; a clip often goes on with other abilities after it.
 if(!busiest){const top=e.slice().sort((a,b)=>b-a)[e.length*.05|0];let s=0;while(s<e.length-4&&!(e[s]>top*.22&&e[s+1]>top*.22))s++;best=Math.max(0,Math.min(e.length-len,s-4))}
 // Start just before it kicks off, so you see the cast and not only the hit.
 const peak=Math.max(...e.slice(best,best+len));let on=best;while(busiest&&on<best+len/2&&e[on]<peak*.12)on++;const start=Math.max(0,Math.min(n-1-len,busiest?on-4:on));
 // Crop around the action, never tighter than 60% of the picture.
 const sumc=new Float32Array(cols*rows);for(let f=start;f<Math.min(g.length,start+len);f++)g[f].forEach((v,i)=>sumc[i]+=v);
 const X=new Float32Array(cols),V=new Float32Array(rows);let all=0;sumc.forEach((v,i)=>{X[i%cols]+=v;V[i/cols|0]+=v;all+=v});
 const edge=(a,q)=>{let s=0,lo=0,hi=a.length-1;for(let i=0;i<a.length;i++){s+=a[i];if(s>=all*q){lo=i;break}}s=0;for(let i=a.length-1;i>=0;i--){s+=a[i];if(s>=all*q){hi=i;break}}return[lo*C,(hi+1)*C]};
 const[x0,x1]=edge(X,.04),[y0,y1]=edge(V,.04),r=W/H,w=Math.min(W,Math.max(W*.6,(x1-x0)*1.15,(y1-y0)*1.15*r)),h=w/r;
 const at=(a,b,s,m)=>Math.max(0,Math.min(m-s,(a+b)/2-s/2));return{start:start/FPS,len:len/FPS,x:at(x0,x1,w,W)/W,y:at(y0,y1,h,H)/H,s:w/W};
}
(async()=>{
 fs.mkdirSync(out,{recursive:true});const list=[],bad=[];
 for(const a of want.flatMap(w=>{const[id,keys]=w.split(':');return keys.match(/[PQWER]2?!?/g).map(k=>[id.padStart(4,'0'),k[0],k.includes('2')?'2':'1',k.includes('!')])})){
  const name=a[0]+'_'+a[1],tmp=path.join(require('os').tmpdir(),name+'.webm');
  try{
   const r=await fetch(`${SRC}${a[0]}/ability_${a[0]}_${a[1]}${a[2]}.webm`,{signal:AbortSignal.timeout(120000)});if(!r.ok)throw Error('no clip: '+r.status);
   const b=Buffer.from(await r.arrayBuffer());fs.writeFileSync(tmp,b);const m=moment(motion(tmp),a[3]),cut=`crop=iw*${m.s}:ih*${m.s}:iw*${m.x}:ih*${m.y}`,o=x=>path.join(out,name+x),from=['-ss',m.start.toFixed(3),'-t',m.len.toFixed(3),'-i',tmp,'-an'];
   const look='unsharp=3:3:0.5,eq=saturation=1.12';
   ff([...from,'-vf',`${cut},fps=${FPS},scale=240:164:flags=lanczos,${look},tile=6x5`,'-frames:v','1','-q:v','7',o('.jpg')]);            // Frames in one picture: the app reads JPEG already.
   ff([...from,'-vf',`${cut},fps=${FPS},scale=240:164:flags=lanczos,${look}`,'-loop','0','-c:v','libwebp','-quality','55','-compression_level','6',o('.webp')]); // For looking at on a page.
   ff([...from,'-vf',`${cut},fps=24,scale=240:164:flags=lanczos,${look},format=yuv420p`,'-c:v','libx264','-preset','veryslow','-crf','27','-movflags','+faststart',o('.mp4')]);
   const s=x=>fs.statSync(o(x)).size;list.push({name,source:b.length,jpg:s('.jpg'),webp:s('.webp'),mp4:s('.mp4'),...m});console.log(JSON.stringify(list.at(-1)));
  }catch(x){bad.push(name+': '+x.message);console.log('FAILED',bad.at(-1))}finally{fs.rmSync(tmp,{force:true})}
 }
 fs.writeFileSync(path.join(out,`list-${want[0].split(':')[0]}.json`),JSON.stringify(list));const t=k=>(list.reduce((s,x)=>s+x[k],0)/list.length/1024).toFixed(0)+' KB';
 console.log(list.length,'loops. On average: source',t('source'),'jpg',t('jpg'),'webp',t('webp'),'mp4',t('mp4'));if(bad.length){console.log(bad.length,'failed');process.exitCode=1}
})();
