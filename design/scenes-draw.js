// Draws the five basic marks on a canvas. k is the scale; 13 units of room on top for hops.
function sprites(cdn){const all={};return n=>{if(!all[n]){all[n]=new Image;all[n].src=cdn+'sprite/'+n}return all[n]}}
function draw(g,all,k,sheet,foe,me){
 g.setTransform(1,0,0,1,0,0);g.clearRect(0,0,g.canvas.width,g.canvas.height);g.setTransform(k,0,0,k,0,12*k);g.lineCap=g.lineJoin='round';
 for(const m of all){
  g.globalAlpha=Math.min(1,Math.max(0,m.a));if(!g.globalAlpha)continue;
  if(m.k=='line'){g.strokeStyle=m.c;g.lineWidth=m.w;g.beginPath();m.pts.forEach(([x,y],i)=>i?g.lineTo(x,y):g.moveTo(x,y));g.stroke()}
  else if(m.k=='poly'){g.fillStyle=m.c;g.beginPath();m.pts.forEach(([x,y],i)=>i?g.lineTo(x,y):g.moveTo(x,y));g.fill()}
  else if(m.k=='glow'){if(m.rx<=0||m.ry<=0)continue;const f=g.createRadialGradient(0,0,0,0,0,1);f.addColorStop(0,m.c);f.addColorStop(.45,m.c+'66');f.addColorStop(1,m.c+'00');g.save();g.translate(m.x,m.y);g.scale(m.rx,m.ry);g.fillStyle=f;g.beginPath();g.arc(0,0,1,0,7);g.fill();g.restore()}
  else if(m.k=='disc'){if(m.rx<=0||m.ry<=0)continue;g.fillStyle=m.c;g.beginPath();g.ellipse(m.x,m.y,m.rx,m.ry,0,0,7);g.fill()}
  else{const r=R*m.s,c=m.who=='foe'?foe:me,s=sheet(c.img[0]);g.save();g.beginPath();g.arc(m.x,m.y,r,0,7);g.fillStyle='#1d2024';g.fill();g.clip();if(s.complete&&s.naturalWidth)g.drawImage(s,c.img[1]+2,c.img[2]+2,44,44,m.x-r,m.y-r,2*r,2*r);g.restore();
   g.globalAlpha*=m.glow;if(m.glow>0){g.strokeStyle=m.edge;g.lineWidth=2.6;g.beginPath();g.arc(m.x,m.y,r,0,7);g.stroke()}}
 }
}
