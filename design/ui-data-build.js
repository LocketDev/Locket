// node design/ui-data-build.js: makes ui-data.js from what hexlite saved on this PC (OP.GG and Riot, no player data).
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
fs.writeFileSync(path.join(__dirname, 'ui-data.js'), 'const FLOW=' + JSON.stringify({ patch, champs, items, runes, trees, magic, spells, lanes: JSON.parse(saved('lanes.txt')), guides }) + ';\n');
