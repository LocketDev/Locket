// node design/serve.js, then open http://localhost:4173. Saving a file here reloads the page.
const http = require('http'), fs = require('fs'), path = require('path');
const files = { '/': ['ui.html', 'text/html; charset=utf-8'], '/icons.js': ['icons.js', 'text/javascript'] };
const open = new Set();
let wait;
fs.watch(__dirname, () => { clearTimeout(wait); wait = setTimeout(() => open.forEach(r => r.write('data: reload\n\n')), 100); });
http.createServer((q, r) => {
  if (q.url === '/live') { r.writeHead(200, { 'content-type': 'text/event-stream' }); r.write(':\n\n'); open.add(r); return q.on('close', () => open.delete(r)); }
  const f = files[q.url];
  if (!f) return r.writeHead(404).end();
  let body = fs.readFileSync(path.join(__dirname, f[0]));
  if (q.url === '/') body += '<script>new EventSource("/live").onmessage = () => location.reload()</script>';
  r.writeHead(200, { 'content-type': f[1], 'cache-control': 'no-store' }).end(body);
}).listen(4173, '127.0.0.1');
