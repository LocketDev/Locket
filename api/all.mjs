// Every ranked build and win-rate table in one file, which /v1/all hands out, so a champion a player never picked is there at once.
//
//   node api/all.mjs <file> [CHAMPION ...]    Asks OP.GG about 530 things, six at a time: a minute. all.yml does that once a day.
//
// The first line is `1 <unix time> <patch>`, the last `end <how many lines are between>`. Between them a line is a key as the
// app saves it (src/league/cache.rs), a tab, and what it saves there: a build is OP.GG's text as a JSON string, a table is
// [[enemy, games, wins], ...] and the lane list [[champion, [[games, wins], ... in the order of LANES]], ...].
// No tips: they are OP.GG's own words. The app asks for those one at a time, as it needs them.
import fs from "node:fs";
import { pathToFileURL } from "node:url";
import { championKey, route } from "./worker.mjs";

const OPGG = "https://mcp-api.op.gg/mcp";
const RIOT = "https://ddragon.leagueoflegends.com";
const LANES = ["top", "mid", "jungle", "adc", "support"];
const AT_ONCE = 6; // As many as the Worker.
/** Fewer than this share of what was asked for, and yesterday's file is the better one. */
const ENOUGH = 0.95;

/** OP.GG's lane list, by champion id. It names champions, and the order of the lanes is in its header. */
export function readLanes(text, ids) {
  const order = /^class Positions: ?(.+)$/m.exec(text)?.[1].split(",").map((l) => l.trim());
  if (!order || !/^class \w+: ?champion,play,win$/m.test(text)) throw Error("OP.GG changed its lane list");
  const lists = [...text.slice(text.indexOf("Positions([")).matchAll(/\[([^\]]*)\]/g)].map((m) => m[1]);
  if (lists.length !== order.length) throw Error("OP.GG changed its lane list");
  const all = new Map(), unknown = new Set();
  order.forEach((lane, n) => {
    const at = LANES.indexOf(lane);
    if (at < 0) throw Error("OP.GG has a lane called " + lane);
    for (const [, name, play, win] of lists[n].matchAll(/\w+\(("(?:[^"\\]|\\.)*"),(\d+),(\d+)\)/g)) {
      const id = ids.get(championKey(JSON.parse(name)));
      if (!id) { unknown.add(name); continue }
      if (!all.has(id)) all.set(id, LANES.map(() => [0, 0]));
      all.get(id)[at] = [Number(play), Number(win)];
    }
  });
  return { all, unknown: [...unknown] };
}

/** `io` is the outside world, so tests can replace it: { fetch, now, sleep, say }. `only` names champions, for a try. */
export async function make(io, only = []) {
  const riot = async (p) => { const r = await io.fetch(RIOT + p, { signal: AbortSignal.timeout(20000) }); if (!r.ok) throw Error(`Riot ${r.status}`); return r.json() };
  // From before the first question: nothing in the file is older than it says.
  const at = Math.floor(io.now() / 1000), [patch] = await riot("/api/versions.json");
  const champions = Object.values((await riot(`/cdn/${patch}/data/en_US/champion.json`)).data);
  const ids = new Map(champions.map((c) => [championKey(c.name), Number(c.key)])), names = new Map([...ids].map(([k, id]) => [id, k]));

  let rest = 0; // OP.GG asked for rest until then.
  /** OP.GG's text for one of the Worker's own lookups, or null when it has nothing. */
  async function ask(path) {
    const want = route(path), [name, args] = want.ask;
    for (let n = 1; ; n++) {
      if (rest > io.now()) await io.sleep(rest - io.now());
      let why;
      try {
        const r = await io.fetch(OPGG, {
          method: "POST", signal: AbortSignal.timeout(20000),
          headers: { "content-type": "application/json", accept: "application/json, text/event-stream" },
          body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/call", params: { name, arguments: { ...args, client_app: "locket-cache/1" } } }),
        });
        if (r.status === 429 || r.status === 503) rest = io.now() + Math.min(Math.max(Number(r.headers.get("retry-after")) || 10, 1), 120) * 1000;
        if (r.ok) {
          const v = await r.json(), text = v.result?.content?.[0]?.text;
          if (v.error || v.result?.isError) return null;
          if (typeof text === "string" && want.good(text)) return text;
          why = "an odd answer";
        } else why = `status ${r.status}`;
      } catch (e) { why = e.message }
      if (n === 4) { io.say(`${path}: ${why}`); return null }
      await io.sleep(n * 1500);
    }
  }

  const list = await ask("/v1/lanes");
  if (!list) throw Error("OP.GG sent no lane list");
  const { all: lanes, unknown } = readLanes(list, ids);
  if (unknown.length) io.say(`Riot doesn't know ${unknown.join(", ")}`);
  if (unknown.length > 2) throw Error("Champions are named differently now");
  const games = (id, lane) => lanes.get(id)[lane][0];
  // Any enemy's guide has the whole table. The commonest one's is likeliest to be there already.
  const met = LANES.map((_, lane) => [...lanes.keys()].filter((id) => games(id, lane) > 0).sort((a, b) => games(b, lane) - games(a, lane)));

  const left = met.flatMap((all, lane) => all.filter((id) => !only.length || only.includes(names.get(id))).map((id) => [id, lane]));
  const asked = left.length * 2, lines = [];
  await Promise.all(Array.from({ length: AT_ONCE }, async () => {
    for (let next; (next = left.shift()); ) {
      const [id, lane] = next, name = names.get(id), enemy = met[lane].find((e) => e !== id);
      const build = await ask(`/v1/build/ranked/${LANES[lane]}/${name}`);
      if (build) lines.push([`ranked-${id}-${LANES[lane]}-emerald_plus`, JSON.stringify(build)]);
      const guide = enemy && await ask(`/v1/guide/${LANES[lane]}/${name}/${names.get(enemy)}`);
      const rows = guide ? JSON.parse(guide).data.counters.map((c) => [c.champion_id, c.play, c.win]).filter((r) => r.every(Number.isSafeInteger)) : [];
      if (rows.length) lines.push([`vs-${id}-${LANES[lane]}`, JSON.stringify(rows)]);
    }
  }));
  if (lines.length < asked * ENOUGH || !lines.length) throw Error(`Only ${lines.length} of ${asked} answers came`);
  lines.push(["lanes", JSON.stringify([...lanes])]);
  lines.sort(([a], [b]) => (a < b ? -1 : 1));
  return { asked, came: lines.length - 1, text: [`1 ${at} ${patch}`, ...lines.map((l) => l.join("\t")), `end ${lines.length}`, ""].join("\n") };
}

if (process.argv[1] && import.meta.url === pathToFileURL(fs.realpathSync(process.argv[1])).href) {
  const [to, ...only] = process.argv.slice(2);
  if (!to) { console.error("node api/all.mjs <file> [CHAMPION ...]"); process.exit(1) }
  const from = Date.now();
  try {
    const { asked, came, text } = await make({ fetch, now: Date.now, sleep: (ms) => new Promise((r) => setTimeout(r, ms)), say: (s) => console.log(`${process.env.CI ? "::warning::" : ""}${s}`) }, only);
    fs.writeFileSync(to, text);
    const { gzipSync } = await import("node:zlib");
    console.log(`${came} of ${asked} answers in ${Math.round((Date.now() - from) / 1000)} s, ${Math.round(text.length / 1024)} KB, ${Math.round(gzipSync(text).length / 1024)} KB on the line`);
  } catch (e) { console.error(e.message); process.exit(1) }
}
