// Champions with more than one kind of build, by what they buy: samples of real games → assets/styles.json (F14).
// node tools/styles.js <samples.jsonl> <item.json> [show]    The samples are those of tools/fits.js. `show` only prints them.
const fs = require("fs");
const [, , file, itemFile, show] = process.argv;
const all = JSON.parse(fs.readFileSync(itemFile, "utf8")).data;
const LANES = { TOP: 0, MID: 1, JUNGLE: 2, ADC: 3, SUPPORT: 4 };
// What an item makes of a build, sorted by hand: Riot's tags don't say it. Those that fit any build aren't here.
const KINDS = {
  Crit: [3031, 3036, 6676, 3032, 3085, 6673, 3508, 2523, 3033, 6675, 3094, 3046, 3095, 2512],
  Lethality: [6699, 3179, 3142, 6695, 3814, 6697, 2520, 6698, 6696, 6694],
  "On-hit": [6672, 3153, 3124, 3302, 3087, 3091, 3115],
  Bruiser: [3071, 3161, 6631, 3748, 3073, 3181, 2501, 6610, 6609, 3078, 6333, 6692, 2517, 3074, 3053],
  AP: [4645, 3157, 3089, 6653, 2503, 3152, 6655, 3100, 3116, 3118, 4633, 3135, 6657, 3040, 3003, 3146, 4646, 3137, 8010, 3102, 4629, 4628, 2522, 3165, 4005, 2510],
  Enchanter: [6617, 6620, 2065, 3107, 6616, 6621, 3504, 3222],
  Tank: [3190, 3109, 3050, 3143, 3075, 3065, 3084, 6665, 2504, 3742, 3110, 3068, 2502, 2524, 6662, 2525, 6664, 4401, 8020, 3083, 3121, 3119, 2530],
};
const kind = new Map(Object.entries(KINDS).flatMap(([k, list]) => list.map((i) => [i, k])));
// Looked at by hand: the same build with one other item, or too few players to say. And those in styles.rs, with names of their own.
const OUT = ["75-0", "888-4", "37-4", "27-0", "26-4", "420-0", "106-2", "141-2", "35-2", "110-3", "67-3", "77-2", "56-2", "21-3", "54-0"];
// Dead Man's Plate, Force of Nature and Youmuu's: he runs you down.
const NAMES = { "122-0": { Tank: "Speed" } };
const BUILDS = 40, PLAYERS = 10, SHARE = 0.1; // What a champion, and each kind of build, needs.

const boots = (i) => all[i]?.tags.includes("Boots");
const base = (i) => { while (boots(i) && all[i].from?.some((f) => boots(f) && +f !== 1001)) i = +all[i].from.find((f) => boots(f) && +f !== 1001); return i };
const big = (i) => !boots(i) && all[i]?.gold.total >= 2000 && !all[i].into?.length && !all[i].tags.includes("GoldPer");

const groups = new Map();
let alone = 0;
for (const line of fs.readFileSync(file, "utf8").split("\n")) {
  if (!line) continue;
  const [c, lane, key, , bag, , player] = JSON.parse(line), has = [...new Set(bag.map(base))], n = {};
  for (const i of has) if (kind.has(i)) n[kind.get(i)] = (n[kind.get(i)] ?? 0) + 1;
  const [first, second] = Object.entries(n).sort((a, b) => b[1] - a[1]);
  if (!(lane in LANES) || !first || first[1] + (second?.[1] ?? 0) < 2) continue;
  const k = `${c}-${LANES[lane]}`;
  if (!groups.has(k)) groups.set(k, []);
  groups.get(k).push({ key, has, who: player ?? --alone, kind: first[1] > (second?.[1] ?? 0) ? first[0] : "" });
}

const share = (list, fine) => list.filter(fine).length / list.length;
const out = {};
for (const [k, builds] of [...groups].sort(([a], [b]) => a.localeCompare(b, "en", { numeric: true }))) {
  if (builds.length < BUILDS || OUT.includes(k)) continue;
  const sure = builds.filter((b) => b.kind);
  const kinds = Object.keys(KINDS).map((name) => [name, sure.filter((b) => b.kind === name)]).filter(([, l]) => l.length >= SHARE * sure.length && new Set(l.map((b) => b.who)).size >= PLAYERS).sort((a, b) => b[1].length - a[1].length);
  if (kinds.length < 2) continue;
  out[k] = kinds.map(([name, mine]) => {
    const others = kinds.filter((o) => o[0] !== name).map((o) => o[1]);
    /** What enough of them have, the most common first, and not clearly less than players of the others do. */
    const own = (from, least, times) => [...new Set(mine.flatMap(from))].map((x) => [x, share(mine, (b) => from(b).includes(x)), Math.max(...others.map((o) => share(o, (b) => from(b).includes(x))))])
      // What makes another kind of build is only in this one if many have it.
      .filter(([x, s, o]) => s >= (kind.has(x) && kind.get(x) !== name ? Math.max(least, 0.35) : least) && s >= times * o).sort((a, b) => b[1] - a[1]).map((x) => x[0]);
    return [NAMES[k]?.[name] ?? name, own((b) => [b.key], 0.12, 0), own((b) => b.has.filter((i) => boots(i) && i !== 1001), 0.25, 1.4), own((b) => b.has.filter(big), 0.06, 0.6)];
  });
  if (show) for (const [n, [name, keys, shoes, items]] of out[k].entries()) console.log(n ? " ".repeat(7) : k.padEnd(7), name.padEnd(10), String(kinds[n][1].length).padStart(4), keys.join(" "), "|", shoes.map((i) => all[i].name).join(", "), "|", items.map((i) => all[i].name).join(", "));
}
if (!show) fs.writeFileSync("assets/styles.json", JSON.stringify(out).replace(/]],"/g, ']],\n"') + "\n");
console.log(`${Object.keys(out).length} champions and lanes`);
