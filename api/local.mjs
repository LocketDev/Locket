// The Worker on this PC, asking the real OP.GG: node api/local.mjs, then http://localhost:4180/v1/build/ranked/top/AATROX
import http from "node:http";
import { make } from "./worker.mjs";

/** Cloudflare's cache, in memory. Expiry follows `now`. */
export function memory(now = Date.now) {
  const all = new Map();
  return {
    all,
    async match(k) { const e = all.get(k); return e && now() < e.end ? new Response(e.body, { headers: e.headers }) : undefined },
    async put(k, r) { all.set(k, { end: now() + 1000 * Number(/max-age=(\d+)/.exec(r.headers.get("cache-control"))[1]), headers: [...r.headers], body: await r.text() }) },
  };
}

export function serve(answer, port = 0) {
  const server = http.createServer(async (q, s) => {
    const r = await answer(new Request(`http://localhost${q.url}`, { method: q.method }), (p) => p);
    s.writeHead(r.status, [...r.headers].flat()).end(await r.text());
  });
  return new Promise((done) => server.listen(port, "127.0.0.1", () => done(server)));
}

if (import.meta.main) {
  const cache = memory();
  await serve(make({ fetch, cache: () => cache, now: Date.now, oldAfter: 1500, giveUp: 4000 }), 4180);
  console.log("http://localhost:4180/v1/build/ranked/top/AATROX");
}
