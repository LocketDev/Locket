// node tools/site-images.js, after site-app.js: clicks through the website's windows in a browser, then fetches every
// picture they asked for from Riot, shrinks it and saves it in site/public/locket/img. Needs internet.
const fs = require('fs'), path = require('path'), os = require('os'), http = require('http'), { spawn } = require('child_process');
const root = path.join(__dirname, '../site/public'), img = path.join(root, 'locket/img'), CDN = 'https://ddragon.leagueoflegends.com/cdn/';
const browser = process.env.LOCKET_BROWSER || path.join(process.env.LOCALAPPDATA, 'imput/Helium/Application/chrome.exe');
const types = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.css': 'text/css' }, sleep = ms => new Promise(r => setTimeout(r, ms));
const server = http.createServer((q, s) => {
  let f = path.join(root, q.url.split('?')[0]); if (f.endsWith(path.sep)) f += 'index.html';
  if (!fs.existsSync(f)) return s.writeHead(404).end();
  s.writeHead(200, { 'content-type': types[path.extname(f)] || 'application/octet-stream' }).end(fs.readFileSync(f));
});
server.listen(0, '127.0.0.1', async () => {
  const profile = fs.mkdtempSync(path.join(os.tmpdir(), 'locket-')), port = 9300 + Math.floor(Math.random() * 600);
  const child = spawn(browser, ['--headless=new', '--disable-gpu', '--no-first-run', '--remote-debugging-port=' + port, '--user-data-dir=' + profile, 'about:blank'], { stdio: 'ignore' });
  let send, code = 0;
  try {
    let page; for (let i = 0; i < 60 && !page; i++) { await sleep(200); page = await fetch(`http://127.0.0.1:${port}/json/list`).then(r => r.json()).then(l => l.find(t => t.type == 'page'), () => null) }
    const ws = new WebSocket(page.webSocketDebuggerUrl), wait = new Map, wanted = new Set; let id = 0;
    ws.onmessage = e => { const m = JSON.parse(e.data); wait.get(m.id)?.(m.error ? { error: m.error } : m.result); const u = m.params?.request?.url; if (u?.includes('/locket/img/') && u.endsWith('.webp')) wanted.add(decodeURIComponent(u.split('/locket/img/')[1])) };
    await new Promise(r => ws.onopen = r);
    send = (method, params = {}) => new Promise(r => { wait.set(++id, r); ws.send(JSON.stringify({ id, method, params })) });
    const run = async expression => { const r = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true }); if (r.error || r.exceptionDetails) throw Error(JSON.stringify(r).slice(0, 500)); return r.result.value };
    await send('Network.enable');
    for (const [width, height] of [[1200, 650], [640, 720]]) for (const screen of ['locked', 'ban']) {
      await send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false });
      await send('Page.navigate', { url: 'about:blank' });
      await send('Page.navigate', { url: `http://127.0.0.1:${server.address().port}/locket/app/#${screen}` });
      await sleep(1500);
      // Press everything that changes what's shown.
      const count = q => run(`document.querySelectorAll('${q}').length`), press = async (q, i) => { await run(`document.querySelectorAll('${q}')[${i}]?.click()`); await sleep(120) };
      for (let r = 0; r < Math.max(1, await count('[data-rival]')); r++) {
        await press('[data-rival]', r);
        for (let p = 0; p < Math.max(1, await count('[data-page]')); p++) {
          await press('[data-page]', p);
          for (const q of ['[data-item]', '.duel button']) for (let i = 0; i < await count(q); i++) await press(q, i);
        }
      }
      for (let i = 0; i < await count('[data-ban]'); i++) await press('[data-ban]', i);
      await sleep(1000);
    }
    let bytes = 0;
    for (const name of wanted) {
      const art = /champion\/(centered|loading)\//.test(name), from = CDN + name.replace(/webp$/, art ? 'jpg' : 'png'), res = await fetch(from);
      if (!res.ok) throw Error(res.status + ' ' + from);
      // Twice the size it's seen at: 960 wide for art, 96 for an icon.
      const data = await run(`(async()=>{const i=new Image;i.src='data:image/${art ? 'jpeg' : 'png'};base64,${Buffer.from(await res.arrayBuffer()).toString('base64')}';await i.decode();const k=Math.min(1,${art ? 960 : 96}/i.width),c=document.createElement('canvas');c.width=Math.round(i.width*k);c.height=Math.round(i.height*k);const g=c.getContext('2d');g.imageSmoothingQuality='high';g.drawImage(i,0,0,c.width,c.height);return c.toDataURL('image/webp',.86).split(',')[1]})()`);
      const to = path.join(img, name), out = Buffer.from(data, 'base64'); fs.mkdirSync(path.dirname(to), { recursive: true }); fs.writeFileSync(to, out); bytes += out.length;
    }
    console.log(wanted.size, 'pictures,', Math.round(bytes / 1024), 'KB');
  } catch (e) { console.error(e.message); code = 1 }
  finally {
    // Always shut the browser, the server and the temp profile down, even on error.
    if (send) try { await Promise.race([send('Browser.close'), sleep(3000)]) } catch {}
    child.kill(); server.close(); await sleep(500); fs.rmSync(profile, { recursive: true, force: true });
  }
  process.exit(code);
});
