// node design/flow-build.js: makes flow-data.js from what hexlite saved on this PC (OP.GG and Riot, no player data).
const fs = require('fs'), path = require('path'), home = path.join(process.env.LOCALAPPDATA, 'hexlite'), patch = fs.readFileSync(path.join(home, 'patch.txt'), 'utf8').trim();
const riot = n => JSON.parse(fs.readFileSync(path.join(home, patch, n + '.json'), 'utf8')), saved = f => fs.readFileSync(path.join(home, 'builds', f), 'utf8').replace(/^.*\n/, ''), files = fs.readdirSync(path.join(home, 'builds'));
const champs = {}, items = {}, runes = {}, trees = {};
for (const c of Object.values(riot('champion').data)) champs[c.key] = [c.name, c.image.full.replace('.png', '')];
const guides = {}, used = new Set(), all = riot('item').data;
for (const f of files) {
  const m = f.match(/^guide-(\d+)-(\w+)-(\d+)\.txt$/); if (!m) continue;
  const [tip, buys, pages, slots] = JSON.parse(saved(f)), s = slots.map(x => x.slice(0, 4)), boots = JSON.parse(buys).filter(x => all[x[0]]?.tags.includes('Boots') && x[2] > .02).slice(0, 3); [...s.flat(), ...boots].forEach(x => used.add(x[0]));
  ((guides[m[1]] ??= { lane: m[2], into: {} }).into)[m[3]] = { tip, pages: JSON.parse(pages), slots: s, boots };
}
for (const c in guides) { const f = `vs-${c}-${guides[c].lane}.txt`; if (files.includes(f)) guides[c].vs = JSON.parse(saved(f)) }
// The usual start, spells and skill order.
for (const c in guides) {
  const t = saved(`ranked-${c}-${guides[c].lane}-emerald_plus.txt`), a = t.slice(t.indexOf('LolGetChampionAnalysis("')), lists = [...a.matchAll(/CoreItems\((\[[\d,]+\])/g)].map(m => JSON.parse(m[1]));
  guides[c].start = lists[2]; guides[c].spells = lists.at(-1); guides[c].skills = JSON.parse(a.match(/Skills\((\[[^\]]+\])/)[1]); lists[2].forEach(i => used.add(i));
  const f = path.join(home, patch, 'champion', champs[c][1] + '.json'); if (fs.existsSync(f)) { const d = Object.values(JSON.parse(fs.readFileSync(f, 'utf8')).data)[0]; guides[c].icons = d.spells.map(s => [s.name, s.image.full]) }
}
// The part to buy on the first trip home: the dearest one.
const part = i => (all[i].from || []).filter(p => all[p].gold.total >= 700).sort((a, b) => all[b].gold.total - all[a].gold.total)[0];
// Items for the example scoreboard.
for (const i of [1054, 1055, 3051, 1001, 2508, 1052, 6692, 3047, 3071, 6699, 3142, 3158, 3006, 6672, 3031, 3134, 1036, 1028, 3067, 3111, 3009, 1037, 3044, 3340, 6610, 3133, 3504, 3114]) if (all[i]) used.add(i);
for (const i of [...used]) { const p = all[i] && part(i); if (p) used.add(+p) }
const plain = t => t.replace(/<br>/g, ' ').replace(/<[^>]+>/g, '').replace(/\s+/g, ' ').replace(/ ([.,])/g, '$1').trim();
for (const i of used) if (all[i]) {
  const d = all[i].description, stats = (d.match(/<stats>(.*?)<\/stats>/)?.[1] || '').split('<br>').map(plain).filter(Boolean), rest = d.replace(/.*<\/stats>/, '').split(/(?=<(?:passive|active)>)/).filter(x => /^<(passive|active)>/.test(x));
  items[i] = [all[i].name, all[i].gold.total, stats, rest.map(x => { const m = x.match(/^<(\w+)>(.*?)<\/\1>(.*)/); return [plain(m[2]), plain(m[3]), m[1] == 'active' ? 1 : 0] }).filter(x => x[1]), +part(i) || 0];
}
const magic = {}; for (const c of Object.values(riot('champion').data)) magic[c.key] = c.info.magic > c.info.attack ? 1 : 0;
const spells = {}; for (const x of Object.values(riot('summoner').data)) spells[x.key] = [x.name, x.image.full, plain(x.description), +x.cooldownBurn];
for (const t of riot('runesReforged')) { trees[t.id] = [t.name, t.icon, t.slots.map(s => s.runes.map(r => r.id))]; for (const r of t.slots.flatMap(s => s.runes)) runes[r.id] = [r.name, r.icon, plain(r.shortDesc)] }
fs.writeFileSync(path.join(__dirname, 'flow-data.js'), 'const FLOW=' + JSON.stringify({ patch, champs, items, runes, trees, magic, spells, lanes: JSON.parse(saved('lanes.txt')), guides }) + ';\n');
