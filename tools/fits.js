// Which items go with which keystone, for every champion: samples of real games → assets/fits.json (F14).
// node tools/fits.js <samples.jsonl> <item.json> [champion id | check]    With an id it prints that champion instead,
// and `check` tells how many differences are luck and how many are there again in the other half of the players.
// A sample is [champion, lane, keystone, second tree, [items], won, player]. A player is a number, never a name; games
// without one are from different players. The order of the items says nothing about which was bought first.
const fs = require("fs");
const [, , file, itemFile, only] = process.argv;
const items = JSON.parse(fs.readFileSync(itemFile, "utf8")).data;
const LANES = { TOP: 0, MID: 1, JUNGLE: 2, ADC: 3, SUPPORT: 4 };

const DORANS = [1054, 1055, 1056];

const of = (id) => items[id] ?? {};
const isBoots = (id) => of(id).tags?.includes("Boots");
/** Upgraded boots count as the ones they're made from. */
const base = (id) => { while (isBoots(id) && of(id).from?.some((f) => isBoots(+f) && +f !== 1001)) id = +of(id).from.find((f) => isBoots(+f)); return id };
// 2422 are the free boots of a rune, so having them says nothing about what goes with it.
const finished = (id) => isBoots(id) ? id !== 1001 && id !== 2422 : of(id).gold?.total >= 2000 && !(of(id).into?.length);

const groups = new Map();
let alone = 0;
for (const line of fs.readFileSync(file, "utf8").split("\n")) {
  if (!line) continue;
  const [c, lane, key, sub, bag, , player] = JSON.parse(line);
  const has = [...new Set(bag.map(base).filter(finished))];
  if (LANES[lane] === undefined || !has.length) continue;
  const k = `${c}-${LANES[lane]}`;
  if (!groups.has(k)) groups.set(k, []);
  groups.get(k).push({ key, sub, has, who: player ?? --alone, start: DORANS.find((i) => bag.includes(i)) });
}

const LEAST = 8; // Different players with some runes before they say anything.
const RARE = 0.05; // The share of games an item needs to be looked at.
const HOLD = 2; // This many average games are added, so that nothing becomes never or always.
const LUCK = 0.15; // The share of the differences that may be luck at most, since every item is tried. `check` measures about 5%.
const ALIKE = 0.5; // How alike one player's games are: 0 is not at all, 1 is always the same build.

/** One player's games are alike, so each further game of theirs counts for less. */
const weights = new WeakMap();
function weigh(list) {
  let w = weights.get(list);
  if (w) return w;
  const games = new Map();
  for (const s of list) games.set(s.who, (games.get(s.who) ?? 0) + 1);
  const of = (s) => 1 / (1 + (games.get(s.who) - 1) * ALIKE);
  const total = list.reduce((a, s) => a + of(s), 0);
  weights.set(list, (w = { of, total, players: games.size }));
  return w;
}
const share = (list, i) => { const w = weigh(list); return list.reduce((a, s) => a + (s.has.includes(i) ? w.of(s) : 0), 0) / w.total };
const enough = (list) => weigh(list).players >= LEAST;

/** How far the share of games with an item may be off, from how much the players differ. */
function spread(list, i, x, both) {
  const w = weigh(list), off = new Map();
  for (const s of list) off.set(s.who, (off.get(s.who) ?? 0) + w.of(s) * ((s.has.includes(i) ? 1 : 0) - x));
  const sum = [...off.values()].reduce((a, d) => a + d * d, 0);
  return Math.max(Math.max(both * (1 - both), 0.02) / w.total, (sum / w.total ** 2) * (w.players / (w.players - 1)));
}

/** The chance of a difference this many standard errors wide, or wider, without a reason. */
function chance(z) {
  const t = 1 / (1 + 0.2316419 * z);
  return 2 * 0.3989423 * Math.exp((-z * z) / 2) * t * (0.3193815 + t * (-0.3565638 + t * (1.781478 + t * (-1.821256 + t * 1.330274))));
}

/** Every item in `mine` or `rest`, with how much more `mine` buys it and the chance that it's luck. */
function compare(mine, rest) {
  if (!enough(mine) || !enough(rest)) return [];
  // Items hardly anyone buys can't change a build, and trying them all only raises the bar for the rest.
  const all = [...mine, ...rest];
  return [...new Set(all.flatMap((s) => s.has))].filter((i) => share(all, i) >= RARE).map((i) => {
    const [x, y] = [share(mine, i), share(rest, i)], [n, m] = [weigh(mine).total, weigh(rest).total], both = (x * n + y * m) / (n + m);
    return { i, more: x - y, p: chance(Math.abs(x - y) / Math.sqrt(spread(mine, i, x, both) + spread(rest, i, y, both))) };
  });
}

/** Each keystone against the others, and each second tree against the others with that keystone. */
function* pairs(all) {
  for (const key of new Set(all.map((s) => s.key))) {
    const mine = all.filter((s) => s.key === key);
    yield [String(key), mine, all.filter((s) => s.key !== key)];
    for (const sub of new Set(mine.map((s) => s.sub))) yield [`${key}/${sub}`, mine.filter((s) => s.sub === sub), mine.filter((s) => s.sub !== sub)];
  }
}

/** The clear differences. The bar is where, over all champions, no more than `LUCK` of them would be luck. */
function clear(groups, bar) {
  const tried = [];
  for (const [k, all] of groups) for (const [name, mine, rest] of pairs(all)) for (const d of compare(mine, rest)) tried.push({ k, name, ...d });
  tried.sort((a, b) => a.p - b.p);
  let last = -1;
  tried.forEach((d, n) => { if (bar === undefined ? d.p <= (LUCK * (n + 1)) / tried.length : d.p <= bar) last = n });
  clear.bar = tried[last]?.p ?? 0;
  return tried.slice(0, last + 1).filter((d) => Math.abs(d.more) >= 0.1);
}

if (only === "check") {
  let seed = 7;
  const random = (n) => (seed = (seed * 16807) % 2147483647) % n;
  /** Everyone keeps their items and gets another player's runes. */
  const shuffled = ([k, all]) => {
    const by = new Map();
    for (const s of all) by.set(s.who, [...(by.get(s.who) ?? []), s]);
    const from = [...by.values()], to = [...from];
    for (let i = to.length - 1; i > 0; i--) { const j = random(i + 1); [to[i], to[j]] = [to[j], to[i]] }
    return [k, from.flatMap((mine, n) => mine.map((s, g) => ({ ...s, key: to[n][g % to[n].length].key, sub: to[n][g % to[n].length].sub })))];
  };
  const count = (found) => `${found.length} differences, ${new Set(found.map((d) => d.k)).size} champions and lanes, ${new Set(found.map((d) => d.k.split("-")[0])).size} champions`;
  console.log("real runes:    ", count(clear(groups)));
  const bar = clear.bar;
  for (let n = 0; n < 3; n++) console.log("shuffled runes:", count(clear([...groups].map(shuffled), bar)));
  let same = 0, seen = 0;
  for (let n = 0; n < 4; n++) {
    const half = new Map(), side = (s) => (half.has(s.who) || half.set(s.who, random(2)), half.get(s.who));
    const other = new Map([...groups].map(([k, all]) => [k, new Map([...pairs(all.filter((s) => side(s)))].map(([name, ...two]) => [name, two]))]));
    for (const d of clear([...groups].map(([k, all]) => [k, all.filter((s) => !side(s))]))) {
      const again = compare(...(other.get(d.k).get(d.name) ?? [[], []])).find((x) => x.i === d.i);
      if (again) { seen++; if (again.more * d.more > 0) same++ }
    }
  }
  console.log(`found in half the players, the same way in the other half: ${same} of ${seen}`);
  process.exit();
}

const found = new Map();
for (const d of clear(groups)) found.set(d.k, [...(found.get(d.k) ?? []), d]);
const out = {};
for (const [k, all] of groups) {
  if (!found.has(k)) continue;
  const items = new Set(found.get(k).map((d) => d.i)), rows = new Map();
  // The second tree only where it changes something about that keystone.
  for (const [name, mine] of pairs(all)) if (enough(mine) && (!name.includes("/") || found.get(k).some((d) => d.name === name))) rows.set(name, mine);
  // Percent of games with each of those items, for everyone (0) and for each of the runes. After them the other usual
  // items: too close to change a build by themselves, but they tell what doesn't belong in one that has changed.
  const usual = [...new Set(all.flatMap((s) => s.has))].filter((i) => !items.has(i) && !isBoots(i) && share(all, i) >= 0.03);
  const list = [...[...items].sort((x, y) => x - y), ...usual.sort((x, y) => x - y)];
  const row = (mine) => list.map((i) => Math.max(1, Math.round((100 * (share(mine, i) * weigh(mine).total + HOLD * share(all, i))) / (weigh(mine).total + HOLD))));
  out[k] = { items: list, clear: [items.size], 0: row(all), ...Object.fromEntries([...rows].map(([name, mine]) => [name, row(mine)])) };
  // The Doran's item most of them start with, among those who still have one.
  for (const [name, mine] of rows) {
    if (name.includes("/")) continue;
    const had = mine.filter((s) => s.start), many = (i) => had.filter((s) => s.start === i).length;
    const top = DORANS.reduce((a, b) => (many(b) > many(a) ? b : a));
    if (many(top) >= 5 && many(top) * 2 >= had.length) out[k][`start ${name}`] = [top];
  }
  if (only && k.startsWith(only + "-")) for (const [name, mine] of [[0, all], ...rows]) console.log(k, name, mine.length, list.map((i, n) => `${of(i).name} ${out[k][name][n]}`).join(", "));
}
if (!only) {
  const sorted = Object.fromEntries(Object.entries(out).sort(([a], [b]) => a.localeCompare(b, "en", { numeric: true })));
  fs.writeFileSync("assets/fits.json", JSON.stringify(sorted).replace(/},"/g, '},\n"') + "\n");
  console.log(`${Object.keys(sorted).length} champions and lanes of ${groups.size}, ${fs.statSync("assets/fits.json").size} bytes`);
}
