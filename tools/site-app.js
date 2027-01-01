// node tools/site-app.js, then node tools/site-images.js: makes site/public/locket/app, the windows on the website, from the design page's copy of the app.
const fs = require('fs'), path = require('path'), from = path.join(__dirname, '../design'), to = path.join(__dirname, '../site/public/locket/app');
const img = path.join(__dirname, '../site/public/locket/img');
const read = f => fs.readFileSync(path.join(from, f), 'utf8').replace(/\r\n/g, '\n');
const page = read('ui.html'), scripts = [...page.matchAll(/<script src="([^"]+)"/g)].map(m => m[1]).filter(f => !['overlay.js', 'ui-faces.js'].includes(f)); // No game runs on the website: no marks, and no strip of it.
// Where the copy differs from the app, or leads to a screen the website doesn't have.
const fix = { 'ui.js': [["skin:'yours'", "skin:'plain'"], ['mine().some(m=>m[0]==c)?art(c):', ''], ['data:`data-open="${k}"`,', ''], ['!k&&FACES[c]||', ''], ["location.replace('#'+[s.screen,s.size,s.champ,s.seen,s.at].join(','))", '']] };
fs.rmSync(to, { recursive: true, force: true });
fs.mkdirSync(to, { recursive: true });
for (const f of scripts) {
  let s = read(f);
  for (const [a, b] of fix[f] || []) { if (!s.includes(a)) throw Error(`${f} no longer has: ${a}`); s = s.split(a).join(b) }
  // Riot's pictures come from the website, small: tools/site-images.js fetches them.
  if (s.includes('ddragon.leagueoflegends.com') && !s.includes('https://ddragon.leagueoflegends.com/cdn/')) throw Error(`${f} has ddragon but not the CDN url`);
  s = s.split('https://ddragon.leagueoflegends.com/cdn/').join('../img/').replace(/\.(png|jpg)(?=['"`])/g, '.webp');
  // The website only shows mid.
  if (f == 'ui-data.js') {
    if (!/^const FLOW=(.*);\n$/s.test(s)) throw Error(`${f} no longer has the FLOW line`);
    s = s.replace(/^const FLOW=(.*);\n$/s, (_, d) => { const F = JSON.parse(d); for (const c in F.guides) if (F.guides[c].lane != 'mid') delete F.guides[c]; return 'const FLOW=' + JSON.stringify(F) + ';\n' });
  }
  // The stat icons are a file of their own.
  if (f == 'ui-icons.js') {
    if (!/"sheet":"data:image\/png;base64,([^"]+)"/.test(s)) throw Error(`${f} no longer has the sheet`);
    s = s.replace(/"sheet":"data:image\/png;base64,([^"]+)"/, (_, data) => { fs.mkdirSync(img, { recursive: true }); fs.writeFileSync(path.join(img, 'stats.png'), Buffer.from(data, 'base64')); return '"sheet":""' });
  }
  fs.writeFileSync(path.join(to, f), s);
}
const css = page.match(/<style>([\s\S]*?)<\/style>/)[1].replace(/barlow-(\d+)\.woff2/g, '../barlow-$1.woff').replace(/url\(barlow/g, 'url(../barlow');
fs.writeFileSync(path.join(to, 'app.css'), css + read('duels-scene.css') + `
html,body{background:var(--page);overflow:hidden}
#bar,#note{display:none}
#win{margin:0!important;transform:scale(var(--k,1));transform-origin:0 0}
.sheet .top5 .foes{order:1!important;margin:6px 0 0!important}
.st{background-image:url(../img/stats.png)}
#page[data-is=ban] .two>section+section .card{cursor:default;background:var(--card)}
`);
fs.writeFileSync(path.join(to, 'embed.js'), `// index.html#locked or #ban: that screen, as large as the frame. A narrow frame gets the app's small window.
const OVER=()=>()=>'';
(()=>{const screen=location.hash.slice(1).split(',')[0]||'locked',small=innerWidth<=720,[w]=small?[640,720]:[1920,1040];
history.replaceState(null,'','#'+[screen,small?'640x720':'1920x1040',103,'yes']);
const fit=()=>document.documentElement.style.setProperty('--k',innerWidth/w);fit();addEventListener('resize',fit);
addEventListener('click',e=>{if(e.target.closest('[data-open],[data-screen]'))e.stopImmediatePropagation()},true);
addEventListener('keydown',e=>{if(e.key=='Escape')e.stopImmediatePropagation()},true);
document.documentElement.addEventListener('mouseleave',()=>document.getElementById('tip').hidden=true)})();
`);
fs.writeFileSync(path.join(to, 'index.html'), `<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Locket</title><meta name="robots" content="noindex"><link rel="stylesheet" href="app.css"></head>
<body><nav id="bar"></nav><p id="note"></p><main id="win"></main><div id="tip" role="tooltip" hidden></div>
${['embed.js', ...scripts].map(f => `<script src="${f}"></script>`).join('\n')}
</body></html>
`);
console.log('site app:', scripts.length + 3, 'files');
