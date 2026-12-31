// node tools/site-art.js [Champion ...]: everyone's art as Locket draws it, in site/public/locket/art. A third of Riot's file, which
// is larger than any window shows. Every deploy of the site makes them (18 MB from Riot), so they're not in git. Needs ImageMagick.
const fs = require('fs'), path = require('path'), { spawnSync } = require('child_process');
const to = path.join(__dirname, '../site/public/locket/art'), CDN = 'https://ddragon.leagueoflegends.com/', AT_ONCE = 8;
// ART in src/ui/mod.rs: what the window keeps of an art.
const SIZE = '768x432', QUALITY = '85';
const get = async p => {
  for (let n = 1; ; n++) try {
    const r = await fetch(CDN + p, { signal: AbortSignal.timeout(20000) });
    if (r.status == 403 || r.status == 404) return null; // It has none.
    if (!r.ok) throw Error(r.status + ' ' + p);
    return Buffer.from(await r.arrayBuffer());
  } catch (e) { if (n == 3) throw e; await new Promise(r => setTimeout(r, n * 1000)) }
};
(async () => {
  const [patch] = JSON.parse(await get('api/versions.json'));
  // Named as in the app (`art` in src/league/statics.rs): by the file of the champion's face, but for the one Riot spells differently here.
  const all = Object.values(JSON.parse(await get(`cdn/${patch}/data/en_US/champion.json`)).data).map(c => c.image.full.replace(/\.png$/, '').replace(/^Fiddlesticks$/, 'FiddleSticks'));
  const left = process.argv.length > 2 ? process.argv.slice(2) : all, none = [];
  fs.mkdirSync(to, { recursive: true });
  let many = 0, bytes = 0, was = 0;
  await Promise.all(Array.from({ length: AT_ONCE }, async () => {
    for (let key; key = left.shift();) {
      const art = await get(`cdn/img/champion/centered/${key}_0.jpg`);
      if (!art) { none.push(key); continue }
      const r = spawnSync('convert', ['jpg:-', '-resize', SIZE + '!', '-strip', '-sampling-factor', '4:2:0', '-quality', QUALITY, 'jpg:-'], { input: art, maxBuffer: 1 << 24 });
      if (r.status !== 0 || r.stdout[0] != 0xff || r.stdout[1] != 0xd8) throw Error(`${key}: ${r.error || r.stderr}`);
      fs.writeFileSync(path.join(to, key + '.jpg'), r.stdout);
      many++; bytes += r.stdout.length; was += art.length;
    }
  }));
  // A champion of today can be without for a while, which is no reason to hold up the site. More than that is a mistake.
  if (none.length > 2) throw Error('Riot has no art of ' + none.join(', '));
  if (none.length) console.log('::warning::Riot has no art of ' + none.join(', '));
  console.log(`${many} arts, ${(bytes / 1048576).toFixed(1)} MB instead of ${(was / 1048576).toFixed(1)}`);
})().catch(e => { console.error(e.message); process.exit(1) });
