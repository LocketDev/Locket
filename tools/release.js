// What release.yml and deploy-site.yml run. No dependencies.
//   node tools/release.js key          once: makes the key pair. The secret half goes straight to GitHub, the public half to tools/release.pem
//   node tools/release.js check v0.2.0 the tag is the version in Cargo.toml
//   node tools/release.js version      the version in Cargo.toml, for the installer's name
//   node tools/release.js sign <exe>... writes <exe>.sha256 and, signed with RELEASE_KEY, <exe>.sha256.sig
//   node tools/release.js site         puts the newest published release on the website, if it's the file we signed
const fs = require('fs'), path = require('path'), crypto = require('crypto'), { execFileSync } = require('child_process');
process.chdir(path.join(__dirname, '..'));
const PUBLIC = 'tools/release.pem', SITE = 'site/public/locket', STAGED = 'site/staged';
// One file, and the plain name players expect: run it, and Locket is on the PC.
const EXE = 'locket.exe';
// It goes to R2, which takes 5 TB in one object: this only catches a build that went wrong.
const MAX = 200 * 1024 * 1024;
const NONE = '<span class="download none">Not out yet</span>';
const fail = why => { console.error(`release: ${why}`); process.exit(1) };
const gh = (...a) => execFileSync('gh', a, { encoding: 'utf8' });
const sum = (name, bytes) => `${crypto.createHash('sha256').update(bytes).digest('hex')}  ${name}\n`;
const version = tag => /^v(\d+\.\d+\.\d+)$/.exec(tag || '')?.[1] ?? fail(`${tag} isn't a version such as v0.2.0`);
const own = () => fs.readFileSync('Cargo.toml', 'utf8').match(/^version = "([^"]+)"/m)[1];

/** Why this file may not be handed out, or nothing. */
const wrong = (name, bytes, sums, sig, key) => bytes.length > MAX ? `${bytes.length} bytes, more than the ${MAX} we would ship`
  : bytes.toString('latin1', 0, 2) != 'MZ' ? `${name} isn't a Windows program`
  : sums != sum(name, bytes) ? `the checksum doesn't match ${name}`
  : !crypto.verify(null, Buffer.from(sums), key, Buffer.from(sig, 'base64')) ? `the checksum isn't signed with our key` : '';

const MONTHS = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];
const day = iso => {
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? '' : `${d.getUTCDate()} ${MONTHS[d.getUTCMonth()]} ${d.getUTCFullYear()}`;
};

/** The page with the download in place of "Not out yet". */
const page = (html, v, bytes, tag, at) => {
  const date = day(at);
  return html.includes(NONE) ? html.replace(NONE, `<div class="dl">
    <a class="download" href="/locket/${EXE}" download>Download for Windows</a>
    <p class="small">Version ${v}, ${(bytes / 1e6).toFixed(1)} MB.${date ? ` Released ${date}.` : ''}</p>
    <p class="small">Free, open source (MIT). No account, no ads.</p>
    <p class="small">No admin rights. About 7 MB in the tray. 64-76 MB open.</p>
    <p class="small warn"><b>Windows may warn you.</b> Locket isn't code-signed yet. Press <b>More info</b>, then <b>Run anyway</b>.</p>
    <p class="small">Remove it in Windows' apps list.</p>
    <p class="small"><a href="/locket/${EXE}.sha256" title="SHA-256 checksum">Checksum</a> / <a href="https://github.com/LocketDev/Locket/releases/tag/${tag}" rel="noopener noreferrer">GitHub release</a></p>
  </div>`) : fail(`index.html no longer has: ${NONE}`);
};

const [, , what, ...rest] = process.argv;
if (what == 'key') {
  if (fs.existsSync(PUBLIC)) fail(`${PUBLIC} is there already. A new key means old files no longer check out; delete it first if you mean it`);
  const { publicKey, privateKey } = crypto.generateKeyPairSync('ed25519', { publicKeyEncoding: { type: 'spki', format: 'pem' }, privateKeyEncoding: { type: 'pkcs8', format: 'pem' } });
  execFileSync('gh', ['secret', 'set', 'RELEASE_KEY'], { input: privateKey, stdio: ['pipe', 'inherit', 'inherit'] });
  fs.writeFileSync(PUBLIC, publicKey);
  console.log(`secret RELEASE_KEY set, ${PUBLIC} written`);
} else if (what == 'check') {
  const v = version(rest[0]), mine = own();
  if (v != mine) fail(`the tag says ${v} and Cargo.toml ${mine}`);
  console.log(`version ${v}`);
} else if (what == 'version') {
  console.log(own());
} else if (what == 'sign') {
  const key = process.env.RELEASE_KEY || fail('no RELEASE_KEY'), public = fs.readFileSync(PUBLIC);
  if (!rest.length) fail('name the program to sign');
  for (const file of rest) {
    const name = path.basename(file), bytes = fs.readFileSync(file), sums = sum(name, bytes);
    const sig = crypto.sign(null, Buffer.from(sums), key).toString('base64');
    const why = wrong(name, bytes, sums, sig, public);
    if (why) fail(why);
    fs.writeFileSync(`${file}.sha256`, sums);
    fs.writeFileSync(`${file}.sha256.sig`, sig + '\n');
    console.log(sums.trim());
  }
} else if (what == 'site') {
  if (!process.env.CI) fail('this changes index.html for the deploy only, so it runs on GitHub');
  // A failed question stops the deploy: an empty answer would take the download off the website.
  const rel = JSON.parse(gh('release', 'list', '--exclude-drafts', '--exclude-pre-releases', '--json', 'tagName,isLatest,publishedAt')).find(r => r.isLatest);
  if (!rel) { console.log('no release yet, so no download'); process.exit(0) }
  const tag = rel.tagName, v = version(tag), at = f => path.join(SITE, f), staged = f => path.join(STAGED, f);
  const all = [EXE, `${EXE}.sha256`, `${EXE}.sha256.sig`];
  // The checksum stays beside the page, where it is small enough to live. The program goes to R2, which
  // deploy-site.yml fills from here, because a file this big stops the site's own deploy.
  fs.rmSync(STAGED, { recursive: true, force: true });
  fs.mkdirSync(STAGED, { recursive: true });
  gh('release', 'download', tag, '--dir', STAGED, '--clobber', ...all.flatMap(f => ['--pattern', f]));
  const bytes = fs.readFileSync(staged(EXE)), key = fs.readFileSync(PUBLIC);
  const why = wrong(EXE, bytes, fs.readFileSync(staged(`${EXE}.sha256`), 'utf8'), fs.readFileSync(staged(`${EXE}.sha256.sig`), 'utf8'), key);
  if (why) fail(`${tag}: ${why}`);
  fs.copyFileSync(staged(`${EXE}.sha256`), at(`${EXE}.sha256`));
  fs.copyFileSync(staged(`${EXE}.sha256.sig`), at(`${EXE}.sha256.sig`));
  // version.json is what the app asks for a newer Locket.
  fs.writeFileSync(at('version.json'), JSON.stringify({ version: v }) + '\n');
  fs.writeFileSync(at('index.html'), page(fs.readFileSync(at('index.html'), 'utf8'), v, bytes.length, tag, rel.publishedAt));
  console.log(`${tag} is on the site`);
} else if (what == 'test') {
  const assert = require('assert'), pair = () => crypto.generateKeyPairSync('ed25519'), a = pair(), bytes = Buffer.from('MZ a program'), sums = sum(EXE, bytes);
  const sign = k => crypto.sign(null, Buffer.from(sums), k.privateKey).toString('base64');
  assert.equal(wrong(EXE, bytes, sums, sign(a), a.publicKey), '');
  assert.match(wrong(EXE, Buffer.from('MZ another'), sums, sign(a), a.publicKey), /match/);
  assert.match(wrong('locket-other.exe', bytes, sums, sign(a), a.publicKey), /match/, "a checksum that names another file is not this one");
  assert.match(wrong(EXE, bytes, sums, sign(pair()), a.publicKey), /our key/);
  assert.match(wrong(EXE, Buffer.from('<html>'), sums, sign(a), a.publicKey), /Windows program/);
  assert.match(wrong(EXE, Buffer.alloc(MAX + 1), sums, sign(a), a.publicKey), /more than/);
  assert.equal(version('v0.2.0'), '0.2.0');
  const shown = page(fs.readFileSync(path.join(SITE, 'index.html'), 'utf8'), '1.2.3', 9320416, 'v1.2.3', '2026-12-30T12:00:00Z');
  assert.match(shown, /Version 1\.2\.3, 9\.3 MB\. Released 30 December 2026\./);
  assert.match(shown, /No admin rights\. About 7 MB in the tray\. 64-76 MB open\./);
  assert.match(shown, /<b>Windows may warn you\.<\/b> Locket isn't code-signed yet\. Press <b>More info<\/b>, then <b>Run anyway<\/b>\./);
  assert.match(shown, /href="https:\/\/github\.com\/LocketDev\/Locket\/releases\/tag\/v1\.2\.3"/);
  assert.equal(shown.match(/class="download(?: small)?"/g).length, 1, 'one download, not two');
  assert.ok(!page(fs.readFileSync(path.join(SITE, 'index.html'), 'utf8'), '1.2.3', 9320416, 'v1.2.3', '').includes('Released .'), 'no empty date');
  console.log('release ok');
} else fail('use key, check, version, sign, site or test');
