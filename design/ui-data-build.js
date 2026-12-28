// node design/ui-data-build.js: makes ui-data.js from what hexlite saved on this PC (OP.GG and Riot, no player data), and asks OP.GG for the rest of LANES.
(async () => {
// The example players of the other lanes: five champions each, all into the same opponent. Lux is what a mid player falls back on as support.
const LANES = { top: [[164, 887, 266, 516, 24], 58], jungle: [[876, 141, 254, 120, 59], 64], adc: [[222, 145, 18, 360, 498], 51], support: [[412, 111, 267, 117, 555, 99], 89] };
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
// What isn't saved is asked for once and kept in target/x, one question at a time.
const kept = path.join(__dirname, '../target/x/ui-data-' + patch), builds = {}; fs.mkdirSync(kept, { recursive: true });
const once = async (name, get) => { const f = path.join(kept, name); if (!fs.existsSync(f)) { fs.writeFileSync(f, await get()); await new Promise(r => setTimeout(r, 400)) } return fs.readFileSync(f, 'utf8') };
const opgg = async (tool, args) => {
  const r = await fetch('https://mcp-api.op.gg/mcp', { method: 'POST', headers: { accept: 'application/json, text/event-stream', 'content-type': 'application/json' }, body: JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name: tool, arguments: args } }) });
  const v = await r.json(), t = v.result?.content?.[0]?.text; if (!t || v.result.isError) throw Error(`${r.status} ${JSON.stringify(args)} ${t || JSON.stringify(v)}`.slice(0, 400)); return t;
};
const key = c => champs[c][0].replace(/['.’]/g, '').split(/[^A-Za-z0-9]+/).filter(Boolean).join('_').toUpperCase();
// The ways to play a champion (assets/styles.json), and Kayn's (src/advice/styles.rs, KNOWN).
const PLACE = ['top', 'mid', 'jungle', 'adc', 'support'], WAYS = JSON.parse(fs.readFileSync(path.join(__dirname, '../assets/styles.json'), 'utf8'));
const STYLES = { '141-2': [['Blue', [8128, 9923, 8112], [3158], [6699, 6697, 6696, 3814, 6694, 6695, 3142, 2520, 3179, 3026]], ['Red', [8010], [3047, 3111], [6692, 3071, 6333, 3161, 3065, 2517, 3053, 3742, 3026]]] };
for (const [lane, [mine, foe]] of Object.entries(LANES)) for (const c of mine) {
  const d = JSON.parse(await once(`guide-${c}-${lane}-${foe}.json`, () => opgg('lol_get_lane_matchup_guide', { my_champion: key(c), opponent_champion: key(foe), position: lane }))).data;
  const slots = [...d.single_items].sort((a, b) => a.depth - b.depth).map(s => s.items.map(i => [i.ids[0], i.play]).sort((a, b) => b[1] - a[1])), pages = [];
  for (const r of [...d.runes].sort((a, b) => b.play - a.play)) if ((!pages.length || r.play >= 100) && pages.length < 3 && r.primary_rune_ids.length == 4 && !pages.some(o => o[2][0] == r.primary_rune_ids[0] && o[1] == r.secondary_page_id)) pages.push([r.primary_page_id, r.secondary_page_id, r.primary_rune_ids, r.secondary_rune_ids, r.stat_mod_ids, r.play, r.win]);
  const boots = d.boots.map(b => [b.ids[0], b.play, b.pick_rate]).filter(b => all[b[0]]?.tags.includes('Boots')), g = guides[c] ??= { lane, into: {} };
  g.into[foe] = { tip: d.opponent_champion_tip || '', pages, slots: slots.map(s => s.slice(0, 4)), boots: boots.filter(b => b[2] > .02).slice(0, 3) };
  g.vs = d.counters.map(x => [x.champion_id, x.play, x.win]);
  const ways = STYLES[`${c}-${PLACE.indexOf(lane)}`] || WAYS[`${c}-${PLACE.indexOf(lane)}`];
  if (ways) {
    // Games and wins of what only that way buys, first or second (styles.rs, played).
    const raw = [...d.single_items].sort((a, b) => a.depth - b.depth).slice(0, 2).map(s => s.items.map(i => [i.ids[0], i.play, i.win])), sum = a => a.reduce((t, x) => [t[0] + x[1], t[1] + x[2]], [0, 0]);
    const told = raw.map(s => ways.map(w => sum(s.filter(x => w[3].includes(x[0]) && !ways.some(o => o != w && o[3].includes(x[0])))))), least = n => Math.min(...told[n].map(x => x[0])), n = +(least(1) > least(0));
    const [a, b] = raw.map(sum).map(x => x[1] / x[0]), won = told[n].map(([g, w]) => [g, Math.round(w - (n ? b - a : 0) * g)]);
    const all = ways.map(([name, keys, shoes, own], i) => ({ name, won: won[i], page: keys.map(k => pages.find(p => p[2][0] == k)).find(Boolean) || pages[0], slots: slots.map(s => s.filter(x => own.includes(x[0])).slice(0, 4)), boots: boots.filter(b => shoes.includes(b[0])).slice(0, 2) })).map(w => w.boots.length ? w : { ...w, boots: g.into[foe].boots });
    if (all.every(w => w.slots.slice(0, 3).every(s => s[0]?.[1] >= 30))) g.styles = all.sort((a, b) => b.won[0] - a.won[0]);
  }
  for (const s of [g.into[foe], ...g.styles || []]) [...s.slots.flat(), ...s.boots].forEach(x => used.add(x[0]));
  const w = '.{ids[],play}', i = '_items[].{ids[],play}';
  builds[c] = await once(`build-${c}-${lane}.txt`, () => opgg('lol_get_champion_analysis', { game_mode: 'ranked', champion: key(c), position: lane, tier: 'emerald_plus', desired_output_fields: ['champion', 'position', 'data.runes.{primary_page_id,primary_rune_ids[],secondary_page_id,secondary_rune_ids[],stat_mod_ids[],play,win}', 'data.summoner_spells' + w, 'data.starter_items' + w, 'data.boots' + w, 'data.core_items' + w, 'data.fourth' + i, 'data.fifth' + i, 'data.sixth' + i, 'data.skills.{order[],play}'] }));
}
// The abilities' names and icons.
await Promise.all(Object.keys(guides).map(c => once(champs[c][1] + '.json', async () => (await fetch(`https://ddragon.leagueoflegends.com/cdn/${patch}/data/en_US/champion/${champs[c][1]}.json`)).text())));
// What the best players farm, where that's a fair measure (src/advice/farm.rs).
const best = {}, farm = JSON.parse(fs.readFileSync(path.join(__dirname, '../assets/farm.json'), 'utf8')); for (const c in guides) if (guides[c].lane != 'support' && farm[c]?.[0] >= 4) best[c] = farm[c][0];
// The usual start, spells and skill order.
const abilities = {};
for (const c in guides) {
  const t = builds[c] || saved(`ranked-${c}-${guides[c].lane}-emerald_plus.txt`), a = t.slice(t.indexOf('LolGetChampionAnalysis("')), lists = [...a.matchAll(/CoreItems\((\[[\d,]+\])/g)].map(m => JSON.parse(m[1]));
  guides[c].start = guides[c].lane == 'support' ? [3865, 2003] : lists[2]; guides[c].spells = lists.at(-1); guides[c].skills = JSON.parse(a.match(/Skills\((\[[^\]]+\])/)[1]); lists[2].forEach(i => used.add(i));
  const f = [path.join(home, patch, 'champion'), kept].map(d => path.join(d, champs[c][1] + '.json')).find(fs.existsSync); if (f) {
    const d = Object.values(JSON.parse(fs.readFileSync(f, 'utf8')).data)[0]; guides[c].icons = d.spells.map(s => [s.name, s.image.full]);
    // Each ability's words and cooldown, as the app has them (src/league/words.rs, tell).
    const abs = {}, one = a => [a.name, a.image?.full || '', parseFloat(a.cooldownBurn) >= 1 ? a.cooldownBurn : '', lines(a.description || '').filter(l => !l.s).map(damage).map(line)];
    abs.P = one(d.passive);
    'QWER'.split('').forEach((k, i) => { if (d.spells[i]) abs[k] = one(d.spells[i]) });
    abilities[c] = abs;
  }
}
// The part to buy on the first trip home: the dearest one.
const part = i => (all[i].from || []).filter(p => all[p].gold.total >= 700).sort((a, b) => all[b].gold.total - all[a].gold.total)[0];
// Items for the example scoreboard.
for (const i of [1054, 1055, 3051, 1001, 2508, 1052, 6692, 3047, 3071, 6699, 3142, 3158, 3006, 6672, 3031, 3134, 1036, 1028, 3067, 3111, 3009, 1037, 3044, 3340, 6610, 3133, 3504, 3114, 3865, 3869, 3870, 3871, 3877]) if (all[i]) used.add(i);
for (const i of [...used]) { const p = all[i] && part(i); if (p) used.add(+p) }
// Riot's words as the app reads them (src/league/words.rs): lines of runs, each run [words, tag] or [words, null].
// A line is {t: text, r: runs or null when nothing is coloured, s: in the stats, n: an effect's name, a: an active's name}.
function lines(html) {
  const all = [];
  let now = [], stats = false, name = false, act = false, lineAct = false, quiet = false, named = true, open = [], slotted = false;
  const tidy = w => {
    w = w.replace(/&nbsp;/g, ' ');
    let found = false;
    for (const [o, c] of [['{{', '}}'], ['@', '@']]) {
      let a;
      while ((a = w.indexOf(o)) >= 0) {
        const b = w.indexOf(c, a + o.length);
        if (b < 0) break;
        found = true;
        const before = w.slice(0, a).replace(/\s+$/, '');
        w = w.slice(0, before.endsWith('+') ? before.length - 1 : a) + w.slice(b + c.length);
      }
    }
    return [w.split(/\s+/).filter(Boolean).join(' ').replace(/ ([.,;:)\]])/g, '$1').replace(/\( /g, '('), found];
  };
  const rest = html + '<br>';
  let i = 0;
  while (i < rest.length) {
    let words, raw;
    const lt = rest.indexOf('<', i);
    if (lt < 0) { words = rest.slice(i); raw = 'br'; i = rest.length; }
    else {
      words = rest.slice(i, lt);
      const gt = rest.indexOf('>', lt);
      if (gt < 0) break;
      raw = rest.slice(lt + 1, gt);
      i = gt + 1;
    }
    if (!quiet && words) {
      named = named && (name || !words.trim());
      if (act) lineAct = true;
      now.push([words, open.length ? open[open.length - 1][1] : null]);
    }
    const closing = raw[0] == '/', body = closing ? raw.slice(1) : raw;
    const tag = (body.split(/[\s/]/).find(t => t) || '').toLowerCase();
    if (tag == 'br' || tag == 'li' || tag == 'stats' || tag == 'maintext') {
      const runs = [];
      let owed = false;
      for (const [w0, tg] of now) {
        const lead = /^\s/.test(w0), trail = /\s$/.test(w0);
        const [w, found] = tidy(w0);
        slotted = slotted || found;
        if (!w) { owed = owed || lead || trail; continue; }
        const last = runs[runs.length - 1];
        if ((owed || lead) && !/^[,.;:!?)\]]/.test(w) && last && !/[ (\[]$/.test(last[0])) last[0] += ' ';
        owed = trail;
        runs.push([w, tg]);
      }
      now = [];
      const text = runs.map(r => r[0]).join('');
      // A line all in quotes is a story, and one left ending mid-phrase by a removed number reads broken.
      const story = text.length > 1 && /^['"‘“]/.test(text) && /['"’”]$/.test(text);
      const last = text.replace(/[,.;:)\s]+$/, '').split(' ').pop();
      const dangling = slotted && ['for', 'is', 'of', 'by', 'with', 'to', 'the', 'a', 'an', 'and', 'or', 'deals', 'grant', 'grants', 'gain', 'gains'].includes(last);
      if (!story && !dangling && /[\p{L}\p{N}]/u.test(text)) all.push({ t: text, r: runs.some(r => r[1]) ? runs : null, s: stats, n: named, a: named && lineAct });
      named = true; lineAct = false; slotted = false;
      if (tag == 'stats') stats = !closing;
    } else if (tag == 'passive') name = !closing;
    else if (tag == 'active') { name = !closing; act = !closing; }
    else if (tag == 'flavortext' || tag == 'rules') quiet = !closing;
    else if (closing) { const j = open.map(x => x[0]).lastIndexOf(tag); if (j >= 0) open.splice(j, 1); }
    else {
      const m = tag == 'font' && body.match(/color\s*=\s*['"]?#([0-9a-fA-F]{6})/);
      const own = m ? '#' + m[1].toLowerCase() : null;
      if (tag != 'font' || own) open.push([tag, own || tag]);
    }
  }
  return all;
}
// The kinds of damage in words Riot left plain, tagged as in its other texts (src/league/words.rs, damage).
function damage(l) {
  const r = (l.r || [[l.t, null]]).flatMap(([w, t]) => t ? [[w, t]] : w.split(/((?:magic|physical|true) damage)/i).filter(Boolean).map(x => [x, /^(magic|physical|true) damage$/i.test(x) ? x.toLowerCase().replace(' ', '') : null]));
  return { ...l, r: r.some(x => x[1]) ? r : null };
}
// Items Riot left wordless get the app's own words (src/league/words.rs, written()).
const WRITTEN = { 3865: "<mainText><stats><attention>50%</attention> Base Health Regen<br><attention>25%</attention> Base Mana Regen<br><attention>3</attention> Gold Per 10 Seconds</stats><br><br><passive>Shared Riches</passive><br>A charge every 20 seconds. Near an ally, execute minions below <attention>50%</attention> Health: you both get the kill gold.<br><br><passive>Quest</passive><br>Earn <attention>400</attention> gold to become Runic Compass, gaining <active>Warding</active>.</mainText>" };
// A line for the page: plain text when nothing in it is coloured, else its runs; a name line keeps its mark.
const line = l => l.n ? { n: l.r || l.t } : l.r || l.t;
for (const i of used) if (all[i]) {
  const stats = [], fx = [];
  for (const l of lines(all[i].description || WRITTEN[i] || '')) {
    if (l.s) stats.push(l.t);
    else if (l.n) fx.push([l.t, [], l.a ? 1 : 0]);
    else { if (!fx.length) fx.push(['', [], 0]); fx[fx.length - 1][1].push(line(l)); }
  }
  items[i] = [all[i].name, all[i].gold.total, stats, fx, +part(i) || 0];
}
const magic = {}; for (const c of Object.values(riot('champion').data)) magic[c.key] = c.info.magic > c.info.attack ? 1 : 0;
const spells = {}; for (const x of Object.values(riot('summoner').data)) spells[x.key] = [x.name, x.image.full, lines(x.description || '').filter(l => !l.s).map(line), +x.cooldownBurn];
for (const t of riot('runesReforged')) { trees[t.id] = [t.name, t.icon, t.slots.map(s => s.runes.map(r => r.id))]; for (const r of t.slots.flatMap(s => s.runes)) { const ls = lines(r.longDesc || ''); runes[r.id] = [r.name, r.icon, (ls.length ? ls : lines(r.shortDesc || '')).filter(l => !l.s).map(line)] } }
fs.writeFileSync(path.join(__dirname, 'ui-data.js'), 'const FLOW=' + JSON.stringify({ patch, champs, items, runes, trees, magic, spells, abilities, lanes: JSON.parse(saved('lanes.txt')), best, guides }) + ';\n');
})();
