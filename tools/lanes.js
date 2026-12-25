// How often each champion turned up in each lane in real ranked games → assets/lanes.json. OP.GG's list leaves out the lanes a champion is rarely played in; these counts fill them in (F5).
// node tools/lanes.js <games.jsonl>...    One game a line, [[top, mid, jungle, adc, support], [the other team], ...], as OP.GG's lol_get_summoner_game_detail tells. No player names, read or kept.
// champion id: [games in top, mid, jungle, adc, support]. The same game in two files counts once.
const fs = require("fs");
const games = new Set(), count = {};
for (const file of process.argv.slice(2)) for (const line of fs.readFileSync(file, "utf8").split("\n").filter(Boolean)) {
  const teams = JSON.parse(line).slice(0, 2), key = teams.map(String).sort().join("|");
  if (games.has(key) || teams.some((t) => t.length !== 5 || t.some((c) => !(c > 0)))) continue;
  games.add(key);
  for (const t of teams) t.forEach((c, l) => { (count[c] ??= [0, 0, 0, 0, 0])[l]++ });
}
if (games.size < 600) { console.error(`Only ${games.size} games; under 600 the counts are worse than none.`); process.exit(1) }
fs.writeFileSync("assets/lanes.json", JSON.stringify(count).replace(/],/g, "],\n") + "\n");
const few = Object.values(count).filter((l) => l.reduce((a, b) => a + b) < 20).length;
console.log(`${games.size} games, ${Object.keys(count).length} champions, ${few} of them in fewer than 20`);
