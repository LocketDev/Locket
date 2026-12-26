// node tools/notices.js         writes assets/THIRD_PARTY_NOTICES.txt, which the app carries and Settings opens
// node tools/notices.js check   fails when it no longer matches Cargo.lock; every release does this
// Compiles nothing. Lists what ends up in the exe on Windows, each licence text once.
const fs = require('fs'), path = require('path'), { execFileSync } = require('child_process');
process.chdir(path.join(__dirname, '..'));
const OUT = 'assets/THIRD_PARTY_NOTICES.txt', check = process.argv[2] == 'check';
const meta = JSON.parse(execFileSync('cargo', ['metadata', '--locked', ...(check ? [] : ['--offline']), '--format-version', '1', '--filter-platform', 'x86_64-pc-windows-msvc'], { encoding: 'utf8', maxBuffer: 1 << 28 }));
const packages = new Map(meta.packages.map(p => [p.id, p])), nodes = new Map(meta.resolve.nodes.map(n => [n.id, n]));

// Everything the app is built on, without what's only for building, for tests, or for running inside the compiler.
const used = new Set(), look = id => {
  if (used.has(id) || packages.get(id).targets.every(t => t.kind.includes('proc-macro') || t.kind.includes('custom-build'))) return;
  used.add(id);
  for (const d of nodes.get(id).deps) if (d.dep_kinds.some(k => k.kind == null)) look(d.pkg);
};
look(meta.resolve.root);
used.delete(meta.resolve.root);

const tidy = s => s.replace(/^\uFEFF/, '').replace(/\r\n?/g, '\n').split('\n').map(l => l.trimEnd()).join('\n').replace(/^\n+|\n+$/g, '');
const named = dir => fs.readdirSync(dir).filter(f => /^(licen[cs]e|copying|notice|unlicense|ofl)/i.test(f) && fs.statSync(path.join(dir, f)).isFile()).sort();
/** The licence files of a package: its own, else those of the repository it's in. */
const files = p => {
  let dir = path.dirname(p.manifest_path);
  for (let n = 0; n < 3; n++, dir = path.dirname(dir)) { const all = named(dir); if (all.length) return all.map(f => path.join(dir, f)); if (!p.source?.startsWith('git+')) break }
  return [];
};
const MIT = who => `Copyright (c) ${who}\n\nPermission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:\n\nThe above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.\n\nTHE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.`;

const texts = new Map(), missing = [], add = (text, who) => { const t = tidy(text), key = t.replace(/\s+/g, ' '); if (!texts.has(key)) texts.set(key, { text: t, who: new Set() }); texts.get(key).who.add(who) };
for (const p of [...used].map(id => packages.get(id)).sort((a, b) => a.name.localeCompare(b.name, 'en') || a.version.localeCompare(b.version, 'en', { numeric: true }))) {
  const who = `${p.name} ${p.version}`, own = files(p), either = /\bMIT\b/.test(p.license || '') && !/ AND /.test(p.license);
  // Where MIT is one of the choices, that's the one taken. Notices always come along.
  const mit = own.filter(f => /mit/i.test(path.basename(f))), notices = own.filter(f => /^notice/i.test(path.basename(f)));
  const take = either && mit.length ? [...new Set([...mit, ...notices])] : own;
  if (take.length) for (const f of take) add(fs.readFileSync(f, 'utf8'), who);
  else if (either) add(MIT(p.authors.map(a => a.replace(/ *<.*>/, '')).join(', ') || `the ${p.name} authors`), who);
  else missing.push(`${who} (${p.license})`);
}
// Fonts, and what Rune took from others. A file that moves in a newer Rune stops this here, so nothing goes missing quietly.
const rune = path.resolve(path.dirname(packages.get([...used].find(id => packages.get(id).name == 'rune')).manifest_path), '..');
add(fs.readFileSync('assets/OFL.txt', 'utf8'), 'the Barlow font');
for (const [f, who] of [['rune-text-fonts/assets/Inter-LICENSE.txt', 'the Inter font'], ['rune-text-fonts/assets/IBMPlexMono-LICENSE.txt', 'the IBM Plex Mono font'],
  ['../THIRD_PARTY_NOTICES.md', 'in Rune'], ['rune-a11y/THIRD_PARTY_NOTICES.md', 'in Rune, for screen readers']]) add(fs.readFileSync(path.join(rune, f), 'utf8'), who);
if (missing.length) { console.error('no licence text found for:\n  ' + missing.join('\n  ')); process.exit(1) }

const line = '-'.repeat(78);
const all = `hexlite is made with the work of others. These are their licences.\nMade by tools/notices.js from Cargo.lock.\n\nhexlite itself:\n\n${tidy(fs.readFileSync('LICENSE', 'utf8'))}\n\n`
  + [...texts.values()].map(({ text, who }) => `${line}\n${[...who].join(', ')}\n${line}\n\n${text}\n`).join('\n');
if (check) {
  if (tidy(fs.readFileSync(OUT, 'utf8')) != tidy(all)) { console.error(`${OUT} is out of date: run node tools/notices.js`); process.exit(1) }
  console.log(`${OUT} matches Cargo.lock`);
} else { fs.writeFileSync(OUT, all); console.log(`${OUT}: ${used.size} packages, ${texts.size} texts, ${all.length} bytes`) }
