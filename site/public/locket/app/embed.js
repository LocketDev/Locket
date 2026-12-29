// index.html#locked or #ban: that screen, as large as the frame. A narrow frame gets the app's small window.
const OVER=()=>()=>'';
(()=>{const screen=location.hash.slice(1).split(',')[0]||'locked',small=innerWidth<=720,[w]=small?[640,720]:[1920,1040];
history.replaceState(null,'','#'+[screen,small?'640x720':'1920x1040',103,'yes']);
const fit=()=>document.documentElement.style.setProperty('--k',innerWidth/w);fit();addEventListener('resize',fit);
addEventListener('click',e=>{if(e.target.closest('[data-open],[data-screen]'))e.stopImmediatePropagation()},true);
addEventListener('keydown',e=>{if(e.key=='Escape')e.stopImmediatePropagation()},true);
document.documentElement.addEventListener('mouseleave',()=>document.getElementById('tip').hidden=true)})();
