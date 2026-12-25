// How many minions and how much gold a minute the best players of each champion get → assets/farm.json.
// node tools/farm.js [all]    Asks only for champions that aren't in the file yet; with "all", for everyone, as after a big patch. About 180 small requests to OP.GG, one at a time (0.2 MB). No player names, asked for or kept.
// champion id: [minions a minute, gold a minute, games, 1 when those players clearly farm in different lanes].
const fs = require("fs");
const FIELDS = ["leaderboard[].most_champion_stat.{play,game_length_second,gold_earned,minion_kill,neutral_minion_kill}"];
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

async function top(champion) {
  const r = await fetch("https://mcp-api.op.gg/mcp", { method: "POST", signal: AbortSignal.timeout(20000), headers: { "content-type": "application/json", accept: "application/json, text/event-stream" },
    body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/call", params: { name: "lol_list_champion_leaderboard", arguments: { region: "EUW", champion, desired_output_fields: FIELDS, client_app: "hexlite/tools" } } }) });
  if (!r.ok) throw new Error(`${r.status}`);
  const t = await r.text(), text = JSON.parse(t.slice(t.indexOf("{"))).result.content[0].text;
  // The order of the numbers is in the answer's own first lines.
  const names = /class MostChampionStat: (.*)/.exec(text)?.[1].split(",").map((s) => s.trim());
  if (!names) throw new Error(text.slice(0, 120));
  return [...text.matchAll(/MostChampionStat\(([^)]*)\)/g)].map((m) => Object.fromEntries(m[1].split(",").map((v, i) => [names[i], +v])));
}
const median = (l) => { const s = [...l].sort((a, b) => a - b), n = s.length >> 1; return s.length % 2 ? s[n] : (s[n - 1] + s[n]) / 2 };

(async () => {
  const versions = await (await fetch("https://ddragon.leagueoflegends.com/api/versions.json")).json();
  const all = Object.values((await (await fetch(`https://ddragon.leagueoflegends.com/cdn/${versions[0]}/data/en_US/champion.json`)).json()).data);
  const out = process.argv[2] === "all" || !fs.existsSync("assets/farm.json") ? {} : JSON.parse(fs.readFileSync("assets/farm.json", "utf8")), failed = [];
  for (const c of all) {
    if (out[c.key]) continue;
    const key = c.name.normalize("NFD").replace(/[\u0300-\u036f]/g, "").replace(/ & /, " ").replace(/['.]/g, "").trim().replace(/\s+/g, "_").toUpperCase();
    let rows;
    for (const name of [key, c.name.replace(/['.]/g, "_").replace(/[\s_]+/g, "_").toUpperCase(), c.id.replace(/([a-z])([A-Z])/g, "$1_$2").toUpperCase(), c.id.toUpperCase()]) {
      try { rows = await top(name); if (rows.length) break } catch (e) { rows = undefined; if (/^(429|5)/.test(e.message)) await wait(5000) }
      await wait(250);
    }
    rows = (rows ?? []).filter((r) => r.play >= 50 && r.game_length_second > 0);
    if (rows.length < 3) { failed.push(c.name); continue }
    const each = (f) => rows.map((r) => f(r) / (r.game_length_second / 60));
    const cs = each((r) => r.minion_kill + r.neutral_minion_kill), wild = rows.map((r) => r.neutral_minion_kill / (r.minion_kill + r.neutral_minion_kill));
    const mixed = Math.max(...cs) > 1.6 * Math.min(...cs) || Math.max(...wild) - Math.min(...wild) > 0.5;
    out[c.key] = [Math.round(median(cs) * 10) / 10, Math.round(median(each((r) => r.gold_earned))), rows.reduce((a, r) => a + r.play, 0), +mixed];
    await wait(250);
  }
  fs.writeFileSync("assets/farm.json", JSON.stringify(out).replace(/],/g, "],\n") + "\n");
  console.log(`${Object.keys(out).length} of ${all.length} champions, patch ${versions[0]}. Missing: ${failed.join(", ") || "none"}`);
})();
