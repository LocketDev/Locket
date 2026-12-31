// OP.GG's answers, shared between everyone who uses Locket. Only fixed lookups, so it is no open proxy.
// Players are never recorded: a saved answer holds OP.GG's text, the time and the patch.
//
//   /v1/build/<ranked|aram>/<lane>/<CHAMPION>   /v1/lane/<CHAMPION>
//   /v1/guide/<lane>/<CHAMPION>/<ENEMY>         /v1/lanes
//   /v1/all                                     Every ranked build and win-rate table, made once a day by all.mjs
//
// The body is OP.GG's text as it came, which is what the app already reads. Any status but 200
// means "ask OP.GG yourself"; 404 means OP.GG has nothing either.

const OPGG = "https://mcp-api.op.gg/mcp";
const RIOT = "https://ddragon.leagueoflegends.com";
const LANES = ["top", "mid", "jungle", "adc", "support"];
const HOUR = 3600;
const KEEP = 30 * 24 * HOUR; // How long an old answer stays around for when OP.GG is down.
const NONE = 300; // How long "OP.GG has nothing" is believed.
const BUSY = 6; // Questions to OP.GG at once, per Worker instance.

const BUILD = ["champion", "position",
  "data.runes.{primary_page_id,primary_rune_ids[],secondary_page_id,secondary_rune_ids[],stat_mod_ids[],play,win}",
  "data.summoner_spells.{ids[],play}",
  "data.starter_items.{ids[],play}", "data.boots.{ids[],play}", "data.core_items.{ids[],play}",
  "data.fourth_items[].{ids[],play}", "data.fifth_items[].{ids[],play}", "data.sixth_items[].{ids[],play}",
  "data.skills.{order[],play}"];

/** `Kai'Sa` → `KAISA`, `Nunu & Willump` → `NUNU_WILLUMP`, the same as `champion_key` in opgg.rs. */
export const championKey = (name) =>
  name.replace(/['.’]/g, "").split(/[^A-Za-z0-9]+/).filter(Boolean).join("_").toUpperCase();

/** What a path asks for: the question for OP.GG, how long its answer is fresh, and whether an answer looks right. */
export function route(path) {
  const [, v, what, ...p] = path.split("/");
  const champ = (c) => /^[A-Z0-9_]{2,24}$/.test(c);
  const lane = (l) => LANES.includes(l);
  const analysis = (champion, game_mode, position, desired_output_fields) =>
    ["lol_get_champion_analysis", { game_mode, champion, position, desired_output_fields }];
  if (v !== "v1") return null;
  if (what === "build" && p.length === 3 && champ(p[2]) && (p[0] === "ranked" ? lane(p[1]) : p[0] === "aram" && p[1] === "mid"))
    return { champions: [p[2]], fresh: 12 * HOUR, ask: analysis(p[2], p[0], p[1], p[0] === "aram" ? [...BUILD, "data.summary.average_stats.{play,win_rate}"] : BUILD), good: (t) => t.startsWith("class ") && t.includes("Runes(") };
  if (what === "lane" && p.length === 1 && champ(p[0]))
    return { champions: [p[0]], fresh: 24 * HOUR, good: (t) => t.startsWith("class ") && t.includes("role_rate"),
      ask: analysis(p[0], "ranked", "mid", ["data.summary.positions[].name", "data.summary.positions[].stats.{role_rate}"]) };
  if (what === "lanes" && p.length === 0)
    return { champions: [], fresh: 24 * HOUR, good: (t) => t.startsWith("class ") && t.length > 1000,
      ask: ["lol_list_lane_meta_champions", { position: "all", desired_output_fields: LANES.map((l) => `data.positions.${l}[].{champion,play,win}`) }] };
  if (what === "guide" && p.length === 3 && lane(p[0]) && champ(p[1]) && champ(p[2]) && p[1] !== p[2])
    return { champions: [p[1], p[2]], fresh: 24 * HOUR, good: (t) => { try { return Array.isArray(JSON.parse(t).data?.counters) } catch { return false } },
      ask: ["lol_get_lane_matchup_guide", { my_champion: p[1], opponent_champion: p[2], position: p[0] }] };
  return null;
}

/** `io` is the outside world, so tests can replace it: { fetch, cache, now, oldAfter, giveUp }. Times in ms. */
export function make(io) {
  const busy = new Map(); // Path → when its question to OP.GG is certainly over.
  let quiet = 0; // OP.GG asked for rest until then.
  let facts = null, tried = 0; // { at, patch, champions }, from Riot.
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  // Only a name for the saved answer, the same for both addresses.
  const at = (path) => `https://locket.gspil.dev${path}?saved`;

  async function load(path) {
    const r = await io.cache().match(at(path));
    if (!r) return null;
    const h = r.headers;
    return { at: Number(h.get("x-at")), patch: h.get("x-patch") ?? "", none: h.get("x-none") === "1", text: await r.text() };
  }
  const save = (path, { patch, none, text }, keep) => io.cache().put(at(path), new Response(text, { headers: {
    "content-type": "text/plain; charset=utf-8", "cache-control": `public, max-age=${keep}`,
    "x-at": String(io.now()), "x-patch": patch, "x-none": none ? "1" : "0",
  } }));

  /** The patch and the champions there are. Looked up behind the scenes, never waited for. */
  async function learn() {
    if (facts && io.now() - facts.at < HOUR * 1000 || io.now() - tried < 60_000) return;
    tried = io.now();
    const get = async (p) => { const r = await io.fetch(RIOT + p, { signal: AbortSignal.timeout(5000) }); if (!r.ok) throw Error(`Riot ${r.status}`); return r.json() };
    const [patch] = await get("/api/versions.json");
    const champions = patch === facts?.patch ? facts.champions
      : Object.values((await get(`/cdn/${patch}/data/en_US/champion.json`)).data).map((c) => championKey(c.name));
    if (!champions.length) return;
    facts = { at: io.now(), patch, champions };
    await save("/facts", { patch, text: JSON.stringify(facts) }, KEEP);
  }

  /** Ask OP.GG once: { text }, { none } when it has nothing, or { later } when it can't answer now. */
  async function ask(want) {
    try {
      const [name, args] = want.ask;
      const r = await io.fetch(OPGG, {
        method: "POST", signal: AbortSignal.timeout(io.giveUp),
        headers: { "content-type": "application/json", accept: "application/json, text/event-stream" },
        body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/call", params: { name, arguments: { ...args, client_app: "locket-cache/1" } } }),
      });
      if (r.status === 429 || r.status === 503) quiet = io.now() + Math.min(Math.max(Number(r.headers.get("retry-after")) || 10, 1), 300) * 1000;
      if (!r.ok) return { later: true };
      const v = await r.json();
      const text = v.result?.content?.[0]?.text;
      if (v.error || v.result?.isError) return { none: true };
      // The guide reports "Invalid position or champion" as an ordinary answer.
      if (typeof text === "string" && /^\s*\{\s*"code"\s*:\s*-32600/.test(text)) return { none: true };
      return typeof text === "string" && want.good(text) ? { text } : { later: true };
    } catch { return { later: true } }
  }

  async function renew(path, want, old) {
    busy.set(path, io.now() + io.giveUp + 1000);
    try {
      const got = await ask(want);
      const patch = facts?.patch ?? "";
      if (got.text) await save(path, { patch, text: got.text }, KEEP);
      // One odd error must not push out a real answer.
      else if (got.none && (!old || old.none)) await save(path, { patch, none: true, text: "" }, NONE);
      return got.text ? { at: io.now(), patch, text: got.text } : got.none ? { none: true } : null;
    } finally { busy.delete(path) }
  }

  const say = (status, text, headers = {}) => new Response(text, { status, headers: {
    "content-type": "text/plain; charset=utf-8", "cache-control": "no-store", "x-content-type-options": "nosniff", ...headers } });
  const give = (s, source) => say(200, s.text, { "x-locket-source": source, "x-locket-age": String(Math.max(0, Math.round((io.now() - s.at) / 1000))), "x-locket-patch": s.patch });
  const nothing = () => say(404, "OP.GG has nothing for this\n");

  /** Today's file. Who has it already is told so, which costs nothing on a slow line. Its age is counted here: players' clocks can be wrong. */
  async function everything(request) {
    // On its way through Cloudflare's packing a tag gets a W/ in front.
    const have = request.headers.get("if-none-match")?.replace(/^W\//, "").replace(/^"|"$/g, "");
    const file = await Promise.resolve().then(() => io.all?.(have)).catch(() => null);
    if (!file) return say(404, "Not made yet\n");
    const headers = { etag: `"${file.etag}"`, "x-locket-age": String(Math.max(0, Math.round((io.now() - file.at) / 1000))) };
    return file.body ? say(200, file.body, headers) : say(304, null, headers);
  }

  /** `allow` says whether this address may ask OP.GG something new. Refused, it gets what's saved, or asks OP.GG itself. */
  return async function answer(request, later, allow = async () => true) {
    if (request.method !== "GET") return say(405, "GET only\n", { allow: "GET" });
    const path = new URL(request.url).pathname.replace(/^\/locket(?=\/)/, ""); // gspil.dev/locket/v1/… and locket.gspil.dev/v1/… are the same.
    if (path === "/v1/all") return everything(request);
    const want = route(path);
    if (!want) return say(404, "No such lookup\n");
    if (!facts) try { facts = JSON.parse((await load("/facts")).text) } catch {}
    later(learn().catch(() => {}));
    // A champion too new for our list is one the app can ask OP.GG about itself.
    if (facts && !want.champions.every((c) => facts.champions.includes(c))) return say(404, "No such champion\n");

    const saved = await load(path);
    const fresh = (s) => s && (s.none || io.now() - s.at < want.fresh * 1000 && (!facts || !s.patch || s.patch === facts.patch));
    if (fresh(saved)) return saved.none ? nothing() : give(saved, "saved");
    const old = saved && !saved.none ? saved : null;
    const may = await allow().catch(() => true); // Before `busy` is looked at: nothing may come between that and renew().

    // Requests can't share a promise on Workers, so a second one for the same thing watches the cache instead.
    const until = io.now() + (old ? io.oldAfter : io.giveUp);
    for (const [k, end] of busy) if (end < io.now()) busy.delete(k);
    if (busy.has(path)) {
      while (busy.has(path) && io.now() < until) await sleep(100);
      const s = await load(path);
      if (fresh(s)) return s.none ? nothing() : give(s, "saved");
    } else if (may && io.now() >= quiet && busy.size < BUSY) {
      const job = renew(path, want, old).catch(() => null);
      later(job); // Finishes and saves even when this answer goes out without it.
      const got = await Promise.race([job, sleep(until - io.now())]);
      if (got?.text) return give(got, "new");
      if (got?.none && !old) return nothing();
    }
    return old ? give(old, "old") : say(503, "OP.GG can't be reached right now\n", { "retry-after": "10" });
  };
}

/** Today's file as R2 has it: { etag, at, body }, without the body for who `have`s it. */
const stored = (bucket) => async (have) => {
  const o = await bucket?.get("all.txt", have ? { onlyIf: { etagDoesNotMatch: have } } : {});
  return o && { etag: o.etag, at: o.uploaded.getTime(), body: o.body };
};
let answer; // One for every request, as it remembers what's being asked.
export default { fetch: (request, env, ctx) => (answer ??= make({ fetch: (...a) => fetch(...a), cache: () => caches.default, now: Date.now, oldAfter: 1500, giveUp: 4000, all: stored(env.FILES) }))(request, (p) => ctx.waitUntil(p),
  async () => !env.LIMIT || (await env.LIMIT.limit({ key: request.headers.get("cf-connecting-ip") ?? "" })).success) };
