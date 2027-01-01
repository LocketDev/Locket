// node tools/faces.js [sheet.png]: where everyone's face is in their art, in assets/faces.json and design/ui-faces.js, for the strip of your game over another page.
// Riot cuts a champion's square icon out of that same art, so it's looked for there, at every place and size. Needs Edge, which reads the pictures.
// What Locket has saved is used first and the rest comes from Riot. Run it when there's a new champion; one without a place gets the usual one.
const http = require('http'), fs = require('fs'), os = require('os'), path = require('path'), { spawn } = require('child_process');
const CDN = 'https://ddragon.leagueoflegends.com/', SAVED = path.join(process.env.LOCALAPPDATA || '', 'Locket/icons'), to = path.join(__dirname, '../assets/faces.json'), sheet = process.argv[2];
// Their icon is from another picture, or too small a part of this one to be found.
const HAND = { AurelionSol: [.57, .37, .17], Braum: [.5, .27, .13], Camille: [.54, .375, .12], Cassiopeia: [.48, .34, .14], Gragas: [.5, .27, .16], Kayle: [.5, .29, .16], Khazix: [.52, .33, .14], Lissandra: [.47, .33, .13], Malphite: [.5, .35, .2], Mel: [.52, .27, .14], Naafiri: [.5, .35, .22], Nasus: [.5, .28, .14], Ornn: [.5, .3, .16], Pyke: [.49, .36, .2], Renekton: [.51, .27, .17], Ryze: [.64, .35, .13], Shaco: [.51, .31, .14], Shen: [.5, .27, .13], Sona: [.49, .29, .14], Taric: [.57, .28, .13], Varus: [.5, .31, .15], Viktor: [.51, .25, .15], Vladimir: [.51, .25, .12], Warwick: [.5, .34, .2], Xerath: [.5, .33, .17], Yasuo: [.52, .28, .12], Zilean: [.51, .31, .14] };
const wait = ms => new Promise(r => setTimeout(r, ms));
const get = async (saved, url) => { try { return fs.readFileSync(path.join(SAVED, saved)) } catch {} const r = await fetch(CDN + url, { signal: AbortSignal.timeout(20000) }); if (!r.ok) throw Error(r.status + ' ' + url); return Buffer.from(await r.arrayBuffer()) };

// Runs in the page. An icon against its art: first coarsely everywhere, then finely around the best few.
async function find(key) {
  const load = async what => { const i = new Image; i.src = `/${what}/${key}`; await i.decode(); return i };
  const grey = (img, w, h) => { const c = new OffscreenCanvas(w, h), x = c.getContext('2d', { willReadFrequently: true }); x.imageSmoothingQuality = 'high'; x.drawImage(img, 0, 0, w, h); const d = x.getImageData(0, 0, w, h).data, g = new Float32Array(w * h * 3); for (let i = 0; i < w * h; i++) for (let k = 0; k < 3; k++) g[i * 3 + k] = d[i * 4 + k]; return g };
  const [art, icon] = await Promise.all([load('art'), load('icon')]);
  const N = 12, t = grey(icon, N + 2, N + 2), T = new Float32Array(N * N * 3); // Its thin frame isn't in the art.
  for (let y = 0; y < N; y++) for (let x = 0; x < N * 3; x++) T[y * N * 3 + x] = t[(y + 1) * (N + 2) * 3 + x + 3];
  const mean = T.reduce((a, b) => a + b) / T.length; let tt = 0; for (let i = 0; i < T.length; i++) { T[i] -= mean; tt += T[i] * T[i] }
  const score = (g, w, x0, y0, z) => { let s = 0, ss = 0, st = 0; const e = z / N; for (let y = 0; y < N; y++) { const row = ((y0 + (y + .5) * e) | 0) * w; for (let x = 0; x < N; x++) { const at = (row + ((x0 + (x + .5) * e) | 0)) * 3, i = (y * N + x) * 3; for (let k = 0; k < 3; k++) { const v = g[at + k]; s += v; ss += v * v; st += v * T[i + k] } } } return st / Math.sqrt(Math.max(1, ss - s * s / T.length) * tt) };
  const look = (w, h, sizes, near) => { const g = grey(art, w, h), all = []; for (const z of sizes) { const a = near ? near.map(n => [Math.max(0, n[1] * w - 4), Math.min(w - z, n[1] * w + 4), Math.max(0, n[2] * h - 4), Math.min(h - z, n[2] * h + 4)]) : [[0, w - z, 0, h - z]]; for (const [x0, x1, y0, y1] of a) for (let y = y0; y <= y1; y++) for (let x = x0; x <= x1; x++) all.push([score(g, w, x, y, z), x / w, y / h, z / w]) } return all.sort((a, b) => b[0] - a[0]) };
  const span = (a, b, by) => { const l = []; for (let z = a; z <= b; z *= by) l.push(z); return l };
  const rough = look(192, 108, span(14, 84, 1.09)).slice(0, 8), fine = look(640, 360, span(Math.min(...rough.map(r => r[3])) * 600, Math.max(...rough.map(r => r[3])) * 690, 1.03), rough)[0];
  return [fine[1] + fine[3] / 2, fine[2] + fine[3] * (art.width / art.height) / 2, fine[3], fine[0]];
}

(async () => {
  const patch = (() => { try { return fs.readFileSync(path.join(SAVED, 'patch.txt'), 'utf8').trim() } catch {} })() || JSON.parse(await (await fetch(CDN + 'api/versions.json')).text())[0];
  const data = JSON.parse(await get(`../${patch}/champion.json`, `cdn/${patch}/data/en_US/champion.json`)).data, all = Object.values(data).map(c => [c.image.full.replace(/\.png$/, ''), +c.key]);
  const file = (what, k) => what == 'icon' ? get(`cdn_img_champion_${k}.png`, `cdn/${patch}/img/champion/${k}.png`) : get(`cdn_img_champion_centered_${k.replace(/^Fiddlesticks$/, 'FiddleSticks')}_0.jpg`, `cdn/img/champion/centered/${k.replace(/^Fiddlesticks$/, 'FiddleSticks')}_0.jpg`);
  const srv = http.createServer(async (q, r) => { const [, what, k] = q.url.split('/'); try { r.end(what == 'art' || what == 'icon' ? await file(what, k) : '<!doctype html>') } catch { r.writeHead(404).end() } }).listen(0, '127.0.0.1');
  await new Promise(r => srv.on('listening', r));
  const prof = fs.mkdtempSync(path.join(os.tmpdir(), 'locket-faces-')), edge = spawn(process.env.EDGE || 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe', ['--headless=new', '--remote-debugging-port=0', '--user-data-dir=' + prof, '--no-first-run', 'about:blank'], { stdio: 'ignore' });
  let port; for (let i = 0; i < 100 && !port; i++) { await wait(200); try { port = fs.readFileSync(path.join(prof, 'DevToolsActivePort'), 'utf8').split('\n')[0] } catch {} }
  const tab = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find(t => t.type == 'page'), ws = new WebSocket(tab.webSocketDebuggerUrl), calls = new Map; await new Promise(r => ws.onopen = r);
  let id = 0; ws.onmessage = m => { const d = JSON.parse(m.data); if (d.id) { calls.get(d.id)(d.result || d); calls.delete(d.id) } };
  const cdp = (method, params = {}) => new Promise(r => { calls.set(++id, r); ws.send(JSON.stringify({ id, method, params })) });
  const run = async e => { const r = await cdp('Runtime.evaluate', { expression: e, awaitPromise: true, returnByValue: true }); if (r.exceptionDetails) throw Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text); return r.result.value };
  try {
    await cdp('Page.navigate', { url: `http://127.0.0.1:${srv.address().port}/` }); await wait(500); await run(`window.find=${find};1`);
    const out = {}, unsure = [], from = Date.now();
    for (const [k, n] of all) { const f = HAND[k] || await run(`find(${JSON.stringify(k)})`); out[n] = f.slice(0, 3).map(v => +v.toFixed(3)); if (f[3] < 0.8) unsure.push(`${k} ${f[3].toFixed(2)}`) }
    const text = '{' + Object.entries(out).map(([k, v]) => `"${k}":[${v}]`).join(',\n') + '}';
    fs.writeFileSync(to, text + '\n'); fs.writeFileSync(path.join(__dirname, '../design/ui-faces.js'), `// Made by tools/faces.js.\nconst FACES=${text};\n`);
    console.log(`${all.length} faces in ${((Date.now() - from) / 1000).toFixed(0)} s.`, unsure.length ? 'Look at: ' + unsure.join(', ') : '');
    if (sheet) { // Everyone with a square around what was found.
      await run(`document.body.style.cssText='margin:0;background:#111;display:grid;grid-template-columns:repeat(12,160px);font:11px sans-serif;color:#fff';document.body.innerHTML=${JSON.stringify(all.map(([k, n]) => { const [x, y, z] = out[n]; return `<div style="position:relative;width:160px;height:90px;overflow:hidden"><img src="/art/${k}" width="160" height="90"><i style="position:absolute;outline:2px solid #0f0;left:${(x - z / 2) * 160}px;top:${y * 90 - z * 80}px;width:${z * 160}px;height:${z * 160}px"></i><b style="position:absolute;left:2px;bottom:1px;text-shadow:0 0 2px #000">${k}</b></div>` }).join(''))};Promise.all([...document.images].map(i=>i.decode().catch(()=>0))).then(()=>1)`);
      const s = await cdp('Page.captureScreenshot', { format: 'png', captureBeyondViewport: true, clip: { x: 0, y: 0, width: 1920, height: Math.ceil(all.length / 12) * 90, scale: 1 } }); fs.writeFileSync(sheet, Buffer.from(s.data, 'base64'));
    }
  } finally { cdp('Browser.close'); await wait(600); ws.close(); srv.close(); edge.kill(); fs.rmSync(prof, { recursive: true, force: true, maxRetries: 5, retryDelay: 300 }) }
})().catch(e => { console.error(e.message); process.exitCode = 1 });
