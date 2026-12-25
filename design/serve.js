// node design/serve.js, then open http://localhost:4173. Saving a file here reloads the page.
const http = require('http'), fs = require('fs'), path = require('path');
const types = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.css': 'text/css; charset=utf-8', '.woff2': 'font/woff2' };
const open = new Set();
let wait;
fs.watch(__dirname, () => { clearTimeout(wait); wait = setTimeout(() => open.forEach(r => r.write('data: reload\n\n')), 100); });
http.createServer((q, r) => {
  if (q.url === '/live') { r.writeHead(200, { 'content-type': 'text/event-stream' }); r.write(':\n\n'); open.add(r); return q.on('close', () => open.delete(r)); }
  const name = q.url === '/' ? 'ui.html' : path.basename(q.url.split('?')[0]), type = types[path.extname(name)], file = path.join(__dirname, name);
  if (!type || !fs.existsSync(file)) return r.writeHead(404).end();
  let body = fs.readFileSync(file);
  if (name.endsWith('.html')) body += '<script>new EventSource("/live").onmessage = () => location.reload()</script>';
  r.writeHead(200, { 'content-type': type, 'cache-control': 'no-store' }).end(body);
}).listen(4173, '127.0.0.1');
