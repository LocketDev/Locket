// What release.yml and deploy-site.yml run. No dependencies.
//   node tools/release.js key          once: makes the key pair. The secret half goes straight to GitHub, the public half to tools/release.pem
//   node tools/release.js check v0.2.0 the tag is the version in Cargo.toml
//   node tools/release.js sign <exe>   writes <exe>.sha256 and, signed with RELEASE_KEY, <exe>.sha256.sig
//   node tools/release.js site         puts the newest published release on the website, if it's the file we signed
const fs = require('fs'), path = require('path'), crypto = require('crypto'), { execFileSync } = require('child_process');
process.chdir(path.join(__dirname, '..'));
const PUBLIC = 'tools/release.pem', SITE = 'site/public/hexlite', EXE = 'hexlite.exe';
const LIMIT = 25 * 1024 * 1024; // Cloudflare's, for one file on a website.
const NONE = '<span class="download none">Not out yet</span>';
const fail = why => { console.error(`release: ${why}`); process.exit(1) };
const gh = (...a) => execFileSync('gh', a, { encoding: 'utf8' });
const sum = exe => `${crypto.createHash('sha256').update(exe).digest('hex')}  ${EXE}\n`;
const version = tag => /^v(\d+\.\d+\.\d+)$/.exec(tag || '')?.[1] ?? fail(`${tag} isn't a version such as v0.2.0`);

/** Why this file may not be handed out, or nothing. */
const wrong = (exe, sums, sig, key) => exe.length > LIMIT ? `${exe.length} bytes, but the website takes ${LIMIT} at most`
  : exe.toString('latin1', 0, 2) != 'MZ' ? "it isn't a Windows program"
  : sums != sum(exe) ? "the checksum doesn't match the file"
  : !crypto.verify(null, Buffer.from(sums), key, Buffer.from(sig, 'base64')) ? "the checksum isn't signed with our key" : '';

/** The page with the download in place of "Not out yet". */
const page = (html, v, bytes) => html.includes(NONE) ? html.replace(NONE, `<a class="download" href="/hexlite/${EXE}" download>Download for Windows</a>
    <p class="small">Version ${v}, ${Math.round(bytes / 1e6)} MB. <a href="/hexlite/${EXE}.sha256">Checksum</a></p>
    <p class="small">If Windows warns you, press More info, then Run anyway. Updating? Quit hexlite first.</p>`) : fail(`index.html no longer has: ${NONE}`);

const [, , what, arg] = process.argv;
if (what == 'key') {
  if (fs.existsSync(PUBLIC)) fail(`${PUBLIC} is there already. A new key means old files no longer check out; delete it first if you mean it`);
  const { publicKey, privateKey } = crypto.generateKeyPairSync('ed25519', { publicKeyEncoding: { type: 'spki', format: 'pem' }, privateKeyEncoding: { type: 'pkcs8', format: 'pem' } });
  execFileSync('gh', ['secret', 'set', 'RELEASE_KEY'], { input: privateKey, stdio: ['pipe', 'inherit', 'inherit'] });
  fs.writeFileSync(PUBLIC, publicKey);
  console.log(`secret RELEASE_KEY set, ${PUBLIC} written`);
} else if (what == 'check') {
  const v = version(arg), own = fs.readFileSync('Cargo.toml', 'utf8').match(/^version = "([^"]+)"/m)[1];
  if (v != own) fail(`the tag says ${v} and Cargo.toml ${own}`);
  console.log(`version ${v}`);
} else if (what == 'sign') {
  const exe = fs.readFileSync(arg), sums = sum(exe), sig = crypto.sign(null, Buffer.from(sums), process.env.RELEASE_KEY || fail('no RELEASE_KEY')).toString('base64');
  const why = wrong(exe, sums, sig, fs.readFileSync(PUBLIC));
  if (why) fail(why);
  fs.writeFileSync(`${arg}.sha256`, sums);
  fs.writeFileSync(`${arg}.sha256.sig`, sig + '\n');
  console.log(sums.trim());
} else if (what == 'site') {
  if (!process.env.CI) fail('this changes index.html for the deploy only, so it runs on GitHub');
  // A failed question stops the deploy: an empty answer would take the download off the website.
  const tag = JSON.parse(gh('release', 'list', '--exclude-drafts', '--exclude-pre-releases', '--json', 'tagName,isLatest')).find(r => r.isLatest)?.tagName;
  if (!tag) { console.log('no release yet, so no download'); process.exit(0) }
  const v = version(tag), at = f => path.join(SITE, f), files = [EXE, `${EXE}.sha256`, `${EXE}.sha256.sig`];
  gh('release', 'download', tag, '--dir', SITE, '--clobber', ...files.flatMap(f => ['--pattern', f]));
  const exe = fs.readFileSync(at(EXE)), why = wrong(exe, ...files.slice(1).map(f => fs.readFileSync(at(f), 'utf8')), fs.readFileSync(PUBLIC));
  if (why) fail(`${tag}: ${why}`);
  fs.writeFileSync(at('version.json'), JSON.stringify({ version: v }) + '\n');
  fs.writeFileSync(at('index.html'), page(fs.readFileSync(at('index.html'), 'utf8'), v, exe.length));
  console.log(`${tag} is on the site`);
} else if (what == 'test') {
  const assert = require('assert'), pair = () => crypto.generateKeyPairSync('ed25519'), a = pair(), exe = Buffer.from('MZ a program'), sums = sum(exe);
  const sign = k => crypto.sign(null, Buffer.from(sums), k.privateKey).toString('base64');
  assert.equal(wrong(exe, sums, sign(a), a.publicKey), '');
  assert.match(wrong(Buffer.from('MZ another'), sums, sign(a), a.publicKey), /match/);
  assert.match(wrong(exe, sums, sign(pair()), a.publicKey), /our key/);
  assert.match(wrong(Buffer.from('<html>'), sums, sign(a), a.publicKey), /Windows program/);
  assert.match(wrong(Buffer.alloc(LIMIT + 1), sums, sign(a), a.publicKey), /at most/);
  assert.match(page(fs.readFileSync(path.join(SITE, 'index.html'), 'utf8'), '1.2.3', 19e6), /Download for Windows<\/a>\s+<p class="small">Version 1\.2\.3, 19 MB/);
  console.log('release ok');
} else fail('use key, check, sign, site or test');
