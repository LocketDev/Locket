// A stand-in for OP.GG with the answers in tests/opgg/e2e.json, so e2e and game don't depend on how it's doing today.
// RECORD=1 asks the real one instead and saves what it says; to start over, delete the file first.
// /_chaos?delay=<ms>&fail=<status> makes every answer slow or fail, /_chaos?off clears it.
import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import type { ChaosConfig } from './types.ts';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const FILE = path.resolve(HERE, '../../tests/opgg/e2e.json');
const record = !!process.env.RECORD;
const asked: string[] = [];
const unknown: string[] = [];
let all = 0;
let saved: Record<string, { text?: string; error?: string; isError?: boolean }> = {};
try {
  saved = JSON.parse(fs.readFileSync(FILE, 'utf8'));
} catch {}
let chaos: ChaosConfig = { delay: 0, fail: 0 };

// The fields asked for are part of the question: with others, a saved answer doesn't have them.
const question = (p: { name: string; arguments: Record<string, unknown> }) => {
  const { client_app, ...args } = p.arguments;
  return p.name + ' ' + JSON.stringify(args);
};

// The same question about someone else. Which matchups are looked up ahead depends on the timing, so one that isn't saved is no
// mistake: it's answered as when OP.GG is down. Asking in another way is: the saved answers are for what Locket used to ask.
const kind = (k: string) => k.replace(/"(\w*champion|\w*position|tier)":"[^"]*"/g, '"$1"');
const kinds = () => Object.keys(saved).map(kind);

const real = async (b: string) => {
  const r = await fetch('https://mcp-api.op.gg/mcp', {
    method: 'POST',
    headers: { 'content-type': 'application/json', accept: 'application/json, text/event-stream' },
    body: b,
    signal: AbortSignal.timeout(15000),
  });
  const v = (await r.json()) as {
    error?: { message: string };
    result?: { content: { text: string }[]; isError?: boolean };
  };
  return v.error ? { error: v.error.message } : { text: v.result!.content[0]!.text, ...(v.result!.isError ? { isError: true } : {}) };
};

const srv = http.createServer((q, r) => {
  let b = '';
  q.on('data', (d) => (b += d)).on('end', async () => {
    const J = (o: unknown, c = 200) => {
      if (r.destroyed || r.writableEnded) return; // Whoever asked gave up while this waited.
      r.writeHead(c, { 'content-type': 'application/json' });
      r.end(JSON.stringify(o));
    };
    if (q.url === '/_asked') return J({ asked, unknown, all, chaos });
    if (q.url!.startsWith('/_chaos')) {
      const u = new URL(q.url!, 'http://x');
      if (u.searchParams.has('off')) chaos = { delay: 0, fail: 0 };
      else {
        if (u.searchParams.has('delay')) chaos.delay = Math.max(0, +u.searchParams.get('delay')! || 0);
        if (u.searchParams.has('fail')) chaos.fail = +u.searchParams.get('fail')! || 0;
      }
      return J(chaos);
    }
    // Our own cache, for whom LOCKET_SHARED_URL is set: only today's file of everything, when there is one (all.txt here, by run.ts).
    if (q.method === 'GET') {
      let f: Buffer | undefined;
      if (q.url === '/v1/all') {
        try {
          f = fs.readFileSync('all.txt');
          all++;
        } catch {}
      }
      r.writeHead(f ? 200 : 503, { etag: 'W/"e2e"', 'x-locket-age': '60' });
      return r.end(f);
    }
    const m = JSON.parse(b) as { method: string; params: { name: string; arguments: Record<string, unknown> } };
    if (m.method !== 'tools/call') return J({ jsonrpc: '2.0', id: 1, result: {} });
    const k = question(m.params);
    asked.push(k);
    if (chaos.delay > 0) await new Promise((ok) => setTimeout(ok, chaos.delay));
    if (chaos.fail > 0) return J({ error: { message: 'chaos ' + chaos.fail } }, chaos.fail);
    if (record)
      try {
        saved[k] = await real(b);
        fs.writeFileSync(FILE, JSON.stringify(Object.fromEntries(Object.entries(saved).sort(([a], [b]) => (a < b ? -1 : 1))), null, 1) + '\n');
      } catch (e) {
        console.log('not recorded:', k, (e as Error).message);
        return J({}, 503);
      }
    const a = saved[k];
    if (!a) {
      kinds().includes(kind(k)) ? console.log('not saved, answered as if OP.GG is down:', k) : unknown.push(k);
      return J({}, 503);
    }
    J({ jsonrpc: '2.0', id: 1, ...(a.error ? { error: { message: a.error } } : { result: { content: [{ type: 'text', text: a.text }], isError: !!a.isError } }) });
  });
});
srv.listen(0, '127.0.0.1', () => fs.writeFileSync('opgg-port.txt', '' + (srv.address() as import('node:net').AddressInfo).port));
