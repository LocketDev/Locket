// node --test api/test.mjs. A pretend OP.GG and Riot; nothing leaves the PC.
import test from "node:test";
import assert from "node:assert/strict";
import { championKey, make, route } from "./worker.mjs";
import { memory, serve } from "./local.mjs";

const TEXT = "class Runes: id\n\nRunes(8010)";
const PATH = "/v1/build/ranked/top/AATROX";
const H = 3600_000;

function world() {
  const w = { time: 1e12, patch: "16.24.1", asked: [], riotDown: false, opgg: () => ok(TEXT), background: [] };
  w.cache = memory(() => w.time);
  w.restart = () => { w.answer = make({ cache: () => w.cache, now: () => w.time, oldAfter: 30, giveUp: 80, fetch: async (url, init) => {
    if (url.includes("ddragon")) {
      if (w.riotDown) throw Error("down");
      return Response.json(url.includes("versions") ? [w.patch] : { data: { a: { name: "Aatrox" }, k: { name: "Kai'Sa" } } });
    }
    w.asked.push(JSON.parse(init.body).params);
    return w.opgg(init);
  } }) };
  w.restart();
  w.settle = async () => { while (w.background.length) await w.background.pop() };
  w.start = (path, method = "GET") => w.answer(new Request(`https://x${path}`, { method }), (p) => w.background.push(p));
  w.get = async (path = PATH, method) => {
    const r = await w.start(path, method);
    const out = { status: r.status, source: r.headers.get("x-locket-source"), age: r.headers.get("x-locket-age"), patch: r.headers.get("x-locket-patch"), text: await r.text() };
    await w.settle();
    return out;
  };
  return w;
}
const ok = (text) => Response.json({ result: { content: [{ text }] } });
const slow = (ms, r = () => ok(TEXT)) => () => new Promise((d) => setTimeout(() => d(r()), ms));

test("one player's question answers the next one's", async () => {
  const w = world();
  const a = await w.get(), b = await w.get();
  assert.deepEqual([a.source, a.text, b.source, b.text], ["new", TEXT, "saved", TEXT]);
  w.restart(); // Another Worker instance, same cache.
  assert.equal((await w.get()).source, "saved");
  assert.equal(w.asked.length, 1);
  assert.equal(w.asked[0].arguments.client_app, "locket-cache/1");
});

test("ten players at once are one question", async () => {
  const w = world();
  w.opgg = slow(20);
  const all = await Promise.all(Array.from({ length: 10 }, () => w.start(PATH)));
  assert.ok(all.every((r) => r.status === 200));
  assert.equal(w.asked.length, 1);
});

test("answers are asked for again after 12 hours or a new patch", async () => {
  const w = world();
  await w.get(); w.time += 60_000; await w.get();
  w.time += 11 * H; assert.equal((await w.get()).source, "saved");
  w.time += 1 * H; assert.equal((await w.get()).source, "new");
  w.time += 2 * H; w.patch = "16.25.1";
  await w.get(); // Notices the patch behind the scenes.
  const r = await w.get();
  assert.deepEqual([r.source, r.patch], ["new", "16.25.1"]);
});

test("a slow or broken OP.GG gets the old answer, with its age", async () => {
  const w = world();
  await w.get(); w.time += 20 * H;
  for (const bad of [slow(60), () => { throw Error("down") }, () => new Response("", { status: 500 }), () => ok("<html>"), () => new Response("junk"), () => Response.json({ error: { message: "odd" } })]) {
    w.time += 13 * H; w.opgg = bad;
    const t = Date.now(), r = await w.start(PATH);
    assert.deepEqual([r.status, r.headers.get("x-locket-source"), await r.text()], [200, "old", TEXT]);
    assert.ok(Date.now() - t < 58, "waited too long");
    assert.ok(Number(r.headers.get("x-locket-age")) >= 13 * 3600);
    await w.settle();
  }
});

test("a slow answer is still saved for the next player", async () => {
  const w = world();
  await w.get(); w.time += 13 * H; w.opgg = slow(50);
  assert.equal((await w.get()).source, "old");
  assert.equal((await w.get()).source, "saved");
});

test("with nothing saved, a failure is quick and not remembered", async () => {
  const w = world();
  w.opgg = () => new Response("", { status: 500 });
  assert.equal((await w.get()).status, 503);
  w.opgg = () => ok(TEXT);
  assert.equal((await w.get()).status, 200);
  w.opgg = slow(500);
  const t = Date.now();
  assert.equal((await w.start("/v1/build/ranked/mid/AATROX")).status, 503);
  assert.ok(Date.now() - t < 200);
});

test("OP.GG having nothing is remembered for five minutes", async () => {
  const w = world();
  w.opgg = () => Response.json({ result: { isError: true, content: [{ text: "no" }] } });
  assert.equal((await w.get()).status, 404); assert.equal((await w.get()).status, 404);
  assert.equal(w.asked.length, 1);
  w.time += 301_000; w.opgg = () => ok(TEXT);
  assert.equal((await w.get()).status, 200);
});

test("OP.GG asking for rest gets it", async () => {
  const w = world();
  w.opgg = () => new Response("", { status: 429, headers: { "retry-after": "60" } });
  await w.get();
  assert.equal((await w.get("/v1/build/ranked/mid/AATROX")).status, 503);
  assert.equal(w.asked.length, 1);
  w.time += 61_000; w.opgg = () => ok(TEXT);
  assert.equal((await w.get()).status, 200);
});

test("at most six questions at once", async () => {
  const w = world();
  w.opgg = slow(20);
  const paths = ["top", "mid", "jungle", "adc", "support"].flatMap((l) => ["AATROX", "KAISA"].map((c) => `/v1/build/ranked/${l}/${c}`));
  const all = await Promise.all(paths.map((p) => w.start(p)));
  assert.deepEqual([w.asked.length, all.filter((r) => r.status === 503).length], [6, 4]);
});

test("one address asking too much gets saved answers only", async () => {
  const w = world(), no = async () => false;
  const ask = async (path, allow) => { const r = await w.answer(new Request(`https://x${path}`), (p) => w.background.push(p), allow); await w.settle(); return [r.status, r.headers.get("x-locket-source")] };
  await w.get();
  assert.deepEqual(await ask(PATH, no), [200, "saved"]);
  w.time += 13 * H;
  assert.deepEqual(await ask(PATH, no), [200, "old"]);
  assert.deepEqual(await ask("/v1/lanes", no), [503, null]); // The app then asks OP.GG itself, and keeps using the cache.
  assert.equal(w.asked.length, 1);
  assert.deepEqual(await ask(PATH, async () => { throw Error("down") }), [200, "new"]); // A broken counter stops nobody.
});

test("both addresses share saved answers", async () => {
  const w = world();
  await w.get();
  assert.equal((await w.get(`/locket${PATH}`)).source, "saved");
  assert.equal((await w.get(`/locket/locket${PATH}`)).status, 404);
  assert.equal(w.asked.length, 1);
});

test("only known lookups reach OP.GG", async () => {
  const w = world();
  await w.get(); w.asked.length = 0;
  for (const p of ["/", "/v1", "/v1/build/urf/mid/AATROX", "/v1/build/ranked/feed/AATROX", "/v1/build/aram/top/AATROX", "/v1/build/ranked/top/aatrox", "/v1/build/ranked/top/NOBODY",
    "/v1/build/ranked/top/AATROX/x", "/v1/guide/top/AATROX/AATROX", "/v1/guide/top/AATROX/%22", "/v1/lanes/x", "/v1/facts", "/facts"]) assert.equal((await w.get(p)).status, 404, p);
  assert.equal((await w.get(PATH, "POST")).status, 405);
  assert.equal((await w.get(`${PATH}?junk=1`)).source, "saved");
  assert.equal(w.asked.length, 0);
});

test("Riot being down changes nothing", async () => {
  const w = world();
  w.riotDown = true;
  assert.equal((await w.get()).status, 200); assert.equal((await w.get()).source, "saved");
});

test("nothing about the player is saved or passed on", async () => {
  const w = world();
  await w.answer(new Request(`https://x${PATH}?me=SECRET`, { headers: { "cf-connecting-ip": "SECRET", "user-agent": "SECRET", cookie: "SECRET" } }), (p) => w.background.push(p));
  await w.settle();
  assert.ok(!JSON.stringify([[...w.cache.all], w.asked]).includes("SECRET"));
});

test("it works over real HTTP", async () => {
  const w = world(), s = await serve(w.answer);
  const r = await fetch(`http://127.0.0.1:${s.address().port}${PATH}`);
  assert.deepEqual([r.status, await r.text()], [200, TEXT]);
  s.close();
});

test("champions are named as in the app", () => {
  for (const [n, k] of [["Kai'Sa", "KAISA"], ["Nunu & Willump", "NUNU_WILLUMP"], ["Dr. Mundo", "DR_MUNDO"], ["Wukong", "WUKONG"], ["Aurelion Sol", "AURELION_SOL"]]) assert.equal(championKey(n), k);
  assert.deepEqual(route("/v1/guide/mid/AHRI/ZED").ask[1], { my_champion: "AHRI", opponent_champion: "ZED", position: "mid" });
});

test("OP.GG's error inside an ordinary answer is never saved as a guide", async () => {
  const w = world();
  w.opgg = () => ok('{"code":-32600,"message":"Invalid position or champion specified"}');
  assert.equal((await w.get("/v1/guide/top/AATROX/KAISA")).status, 404);
  w.opgg = () => ok('{"data":{"counters":[]}}');
  w.time += H;
  assert.equal((await w.get("/v1/guide/top/AATROX/KAISA")).status, 200);
});

test("ARAM builds bring the champion's win rate for the bench", () => {
  const fields = (p) => route(p).ask[1].desired_output_fields.join();
  assert.match(fields("/v1/build/aram/mid/AATROX"), /average_stats/);
  assert.doesNotMatch(fields("/v1/build/ranked/top/AATROX"), /average_stats/);
});
