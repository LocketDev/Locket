// Draws Locket's logo and writes everything made from it. Run after changing it or the version: node tools/logo.js
//   assets/logo/locket.res  the exe's icon and its details in Windows, linked in by build.rs
//   assets/logo/32.png       the tray, 64.png  Settings
//   design/ui.js             the version its Settings say; run node tools/site-app.js after it for the website's copy
//   site favicon             the same shape as SVG, also beside the name on the website
const fs=require('fs'),path=require('path'),zlib=require('zlib');process.chdir(path.join(__dirname,'..'));
const WHITE=[243,244,245],DARK=[16,18,20];
// A white hexagon with a dark one in it and a white one in that, so it shows on a light taskbar too. The numbers are parts of half the picture.
const OUT=.98,HOLE=.62,DOT=.3,inside=(x,y,r)=>(x=Math.abs(x),y=Math.abs(y),x<=r*.866&&y<=r-x*.577);
function draw(z){const N=8,out=Buffer.alloc(z*z*4);
  for(let y=0;y<z;y++)for(let x=0;x<z;x++){let a=0,g=0;for(let i=0;i<N*N;i++){const u=(x+(i%N+.5)/N)/z*2-1,v=(y+((i/N|0)+.5)/N)/z*2-1;if(inside(u,v,OUT)){a++;if(!inside(u,v,HOLE)||inside(u,v,DOT))g++}}
    if(a)for(let c=0;c<3;c++)out[(y*z+x)*4+c]=Math.round((WHITE[c]*g+DARK[c]*(a-g))/a);out[(y*z+x)*4+3]=Math.round(a*255/(N*N))}return out}
const table=Array.from({length:256},(_,n)=>{for(let k=0;k<8;k++)n=n&1?0xedb88320^n>>>1:n>>>1;return n>>>0}),crc=b=>{let c=~0;for(const x of b)c=table[(c^x)&255]^c>>>8;return~c>>>0};
const u16=n=>{const b=Buffer.alloc(2);b.writeUInt16LE(n);return b},u32=n=>{const b=Buffer.alloc(4);b.writeUInt32LE(n>>>0);return b},be=n=>{const b=Buffer.alloc(4);b.writeUInt32BE(n>>>0);return b},cat=(...a)=>Buffer.concat(a.flat()),pad=b=>cat(b,Buffer.alloc(-b.length&3));
function png(z){const p=draw(z),raw=cat(Array.from({length:z},(_,y)=>[Buffer.from([0]),p.subarray(y*z*4,(y+1)*z*4)]).flat()),part=(t,d)=>{const b=cat(Buffer.from(t),d);return cat(be(d.length),b,be(crc(b)))};
  return cat(Buffer.from([137,80,78,71,13,10,26,10]),part('IHDR',cat(be(z),be(z),Buffer.from([8,6,0,0,0]))),part('IDAT',zlib.deflateSync(raw,{level:9})),part('IEND',Buffer.alloc(0)))}
// Windows keeps its icons upside down, blue first, with a mask that's empty here.
function dib(z){const p=draw(z),rows=[];for(let y=z-1;y>=0;y--)for(let x=0;x<z;x++){const i=(y*z+x)*4;rows.push(p[i+2],p[i+1],p[i],p[i+3])}
  return cat(u32(40),u32(z),u32(z*2),u16(1),u16(32),Buffer.alloc(24),Buffer.from(rows),Buffer.alloc((z+31>>5)*4*z))}
const entry=(type,name,data,lang=1033)=>cat(u32(data.length),u32(32),u16(0xffff),u16(type),u16(0xffff),u16(name),u32(0),u16(0x1030),u16(lang),u32(0),u32(0),pad(data));
const sizes=[16,20,24,32,40,48,64,128,256],icons=sizes.map(z=>z==256?png(z):dib(z));
const group=cat(u16(0),u16(1),u16(sizes.length),sizes.map((z,i)=>cat(Buffer.from([z&255,z&255,0,0]),u16(1),u16(32),u32(icons[i].length),u16(i+1))));
const version=fs.readFileSync('Cargo.toml','utf8').match(/^version = "([\d.]+)"/m)[1],[a,b,c]=version.split('.').map(Number);
const wide=s=>Buffer.from(s+'\0','utf16le'),node=(key,value,text,...kids)=>{const head=pad(cat(Buffer.alloc(6),wide(key))),body=cat(pad(cat(head,value)),kids.map(pad));body.writeUInt16LE(body.length,0);body.writeUInt16LE(text?value.length/2:value.length,2);body.writeUInt16LE(text?1:0,4);return body};
const none=Buffer.alloc(0),fixed=cat([0xfeef04bd,0x10000,a<<16|b,c<<16,a<<16|b,c<<16,0x3f,0,0x40004,1,0,0,0].map(u32));
const words={CompanyName:'Locket',FileDescription:'Locket',FileVersion:version,InternalName:'locket',OriginalFilename:'locket.exe',ProductName:'Locket',ProductVersion:version};
const info=node('VS_VERSION_INFO',fixed,false,node('StringFileInfo',none,true,node('040904b0',none,true,...Object.entries(words).map(([k,v])=>node(k,wide(v),true)))),node('VarFileInfo',none,true,node('Translation',cat(u16(0x409),u16(1200)),false)));
const start=cat(u32(0),u32(32),u16(0xffff),u16(0),u16(0xffff),u16(0),Buffer.alloc(16));
fs.mkdirSync('assets/logo',{recursive:true});
fs.writeFileSync('assets/logo/locket.res',cat(start,icons.map((d,i)=>entry(3,i+1,d)),entry(14,1,group),entry(16,1,info)));
for(const z of[32,64])fs.writeFileSync(`assets/logo/${z}.png`,png(z));
const hex=r=>'M'+[[0,-1],[.866,-.5],[.866,.5],[0,1],[-.866,.5],[-.866,-.5]].map(p=>p.map(v=>+(16+16*r*v).toFixed(2)).join(' ')).join('L')+'Z';
const svg=`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><path d="${hex(OUT)}" fill="#f3f4f5"/><path d="${hex(HOLE)}" fill="#101214"/><path d="${hex(DOT)}" fill="#f3f4f5"/></svg>\n`;
fs.writeFileSync('site/public/locket/favicon.svg',svg);
const page=fs.readFileSync('design/ui.js','utf8'),said=/line\('Locket [\d.]+'/;if(!said.test(page))throw Error('design/ui.js no longer says its version');
fs.writeFileSync('design/ui.js',page.replace(said,`line('Locket ${version}'`));
console.log(`version ${version}, res ${fs.statSync('assets/logo/locket.res').size} bytes, png ${[32,64].map(z=>png(z).length)}`);
if(process.argv[2])for(const z of sizes)fs.writeFileSync(path.join(process.argv[2],z+'.png'),png(z));
