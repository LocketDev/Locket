// Packs the installer and really installs, updates and uninstalls with it, silently and as "hexlite-test", so the
// player's own hexlite, its settings and its startup entry are never touched. About 20 s.
//   node tools/installer-test.js target/debug/installer.exe                                with a stand-in for hexlite
//   node tools/installer-test.js target/release/installer.exe target/release/hexlite.exe  with the real one, in the tray, which has to quit when asked
// The real one also takes what's ours out of a fake League. Add --open and it has its window up as well, and updates as the app does. Do that on the hidden desktop:
//   powershell -File tools/e2e/hidden.ps1 node tools/installer-test.js <installer> <hexlite> --open
const fs = require('fs'), os = require('os'), path = require('path'), https = require('https'), { spawn, spawnSync, execFile, execFileSync } = require('child_process');
const [stub, real, mode] = process.argv.slice(2).map((a, i) => i < 2 ? path.resolve(a) : a);
if (!stub) { console.error('name the installer'); process.exit(1) }
process.chdir(path.join(__dirname, '..'));
const APP = 'hexlite-test', out = path.resolve('target/x/installer'), dir = path.join(out, 'a folder'), home = path.join(out, 'home'), data = path.join(home, APP);
const env = { ...process.env, HEXLITE_TEST: '1', LOCALAPPDATA: home, HEXLITE_LEAGUE_DIR: path.join(out, 'League') };

const LIST = `HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\${APP}`, RUN = 'HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run', APPS = `HKCU\\Software\\${APP}`;
const reg = (...a) => spawnSync('reg', a, { encoding: 'utf8' });
const value = (key, name) => /REG_\w+\s+(.*)/.exec(reg('query', key, '/v', name).stdout)?.[1].trim();
const shortcut = path.join(process.env.APPDATA, `Microsoft/Windows/Start Menu/Programs/${APP}.lnk`);
const sleep = ms => new Promise(r => setTimeout(r, ms));
const until = async (f, ms = 20000) => { const from = Date.now(); while (!f() && Date.now() - from < ms) await sleep(100); return f() };
let bad = 0;
const check = (name, ok, got) => { console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : JSON.stringify(got) ?? ''); if (!ok) bad++ };

const payload = real || path.join(process.env.SystemRoot, 'System32/whoami.exe');
const pack = (v, to = path.join(out, v, 'hexlite.exe')) => new Promise((ok, no) => execFile('powershell', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', 'tools/pack.ps1', stub, payload, v, to], (e, said, err) => e ? no(Error(said + err)) : ok(to)));
const run = (exe, to, ...more) => spawnSync(exe, ['/S', ...more, ...(to ? [`/D=${to}`] : [])], { env, timeout: 60000 }).status;
// The uninstaller goes on from a copy in Temp, so its end is when its entry is gone.
const remove = async from => { spawnSync(path.join(from, 'Uninstall.exe'), ['/S'], { env }); return until(() => reg('query', LIST).status != 0 && !fs.existsSync(path.join(from, 'Uninstall.exe'))) };

const copies = () => fs.readdirSync(os.tmpdir()).filter(f => f.startsWith(`${APP}-uninstall-`));
/** The League client of tools/e2e, with a rune page and an item set of ours beside the player's own. */
const league = async () => {
  fs.mkdirSync(path.join(out, 'League'), { recursive: true });
  // Its own certificate, as in tools/e2e/kit.js: that one isn't in git, so GitHub doesn't have it.
  execFileSync('openssl', ['req', '-x509', '-newkey', 'rsa:2048', '-nodes', '-days', '2', '-subj', '/CN=127.0.0.1', '-keyout', 'key.pem', '-out', 'cert.pem'], { cwd: out, stdio: 'ignore', env: { ...process.env, MSYS_NO_PATHCONV: '1', PATH: `${process.env.PATH};C:\\Program Files\\Git\\usr\\bin;C:\\Program Files\\Git\\mingw64\\bin` } });
  const p = spawn(process.execPath, [path.resolve('tools/e2e/fake.js')], { cwd: out, stdio: 'ignore' }), at = path.join(out, 'League/lockfile');
  await until(() => fs.existsSync(at));
  const [, , port, pass] = fs.readFileSync(at, 'utf8').split(':');
  const ask = (method, url, body) => new Promise((ok, no) => https.request({ host: '127.0.0.1', port, path: url, method, rejectUnauthorized: false, auth: `riot:${pass}` }, r => { let b = ''; r.on('data', d => b += d).on('end', () => ok(b && JSON.parse(b))) }).on('error', no).end(body && JSON.stringify(body)));
  await ask('POST', '/lol-perks/v1/pages', { name: 'Hexlite: Ahri Mid', selectedPerkIds: [] });
  await ask('PUT', '/lol-item-sets/v1/item-sets/42/sets', { itemSets: [{ title: 'My own set' }, { title: 'Hexlite: Ahri Mid' }] });
  return { p, holds: async () => { const s = await ask('GET', '/_do/state'); return [...s.pages.map(p => p.name), ...s.sets.itemSets.map(s => s.title)].join() } };
};

const signal = `Local\\${APP}-quit`;
/** hexlite, or something that waits for the same event. Comes back once it's there. */
const start = async (exe, how = '--tray') => {
  const p = real ? spawn(exe, [how], { env, stdio: 'ignore' })
    : spawn('powershell', ['-NoProfile', '-Command', `$e=New-Object Threading.EventWaitHandle($false,'ManualReset','${signal}');[void]$e.WaitOne(60000)`], { stdio: 'ignore' });
  execFileSync('powershell', ['-NoProfile', '-Command', `$e=$null;foreach($i in 1..100){if([Threading.EventWaitHandle]::TryOpenExisting('${signal}',[ref]$e)){exit 0};Start-Sleep -Milliseconds 100};exit 1`]);
  p.on('exit', () => p.gone = true);
  return p;
};

const clean = () => { for (const k of [LIST, APPS]) reg('delete', k, '/f'); reg('delete', RUN, '/v', APP, '/f'); fs.rmSync(shortcut, { force: true }); fs.rmSync(out, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 }) };
(async () => {
  clean(); fs.mkdirSync(home, { recursive: true });
  const [now, old] = await Promise.all([pack('0.10.0'), pack('0.9.0')]), exe = path.join(dir, 'hexlite.exe'), running = [];
  console.log(`installer ${fs.statSync(now).size} bytes, from ${fs.statSync(payload).size}`);
  try {
    let code = run(now, dir);
    check('installs, without stopping itself', code === 0 && fs.existsSync(exe) && fs.readFileSync(exe).equals(fs.readFileSync(payload)), code);
    check('is in the apps list and the Start menu', value(LIST, 'DisplayVersion') == '0.10.0' && parseInt(value(LIST, 'EstimatedSize')) > 0 && fs.existsSync(shortcut), reg('query', LIST).stdout);
    check('the uninstaller is only that', fs.statSync(path.join(dir, 'Uninstall.exe')).size == fs.statSync(stub).size);
    check("doesn't start with Windows unasked", !value(RUN, APP), value(RUN, APP));

    reg('add', RUN, '/v', APP, '/d', 'kept', '/f');
    let app = await start(exe); running.push(app);
    code = run(now);
    check('an update closes hexlite and lands in the same folder', code === 0 && await until(() => app.gone, 3000) && value(APPS, 'InstallDir') == dir && !fs.existsSync(path.join(dir, 'hexlite.new')), [code, app.gone, value(APPS, 'InstallDir')]);
    check('and keeps starting with Windows', value(RUN, APP) == `"${exe}" --tray`, value(RUN, APP));

    code = run(old);
    check("an older one doesn't replace it by itself", code === 3 && value(LIST, 'DisplayVersion') == '0.10.0', [code, value(LIST, 'DisplayVersion')]);

    // Half a download.
    const half = path.join(out, 'half.exe'), bytes = fs.readFileSync(now); bytes.fill(0, fs.statSync(stub).size + 1000, fs.statSync(stub).size + 3000); fs.writeFileSync(half, bytes);
    code = run(half);
    check('a broken download changes nothing', code === 2 && fs.readFileSync(exe).equals(fs.readFileSync(payload)), code);

    if (mode) {
      app = await start(exe, mode); running.push(app);
      await sleep(1500);
      code = run(now, '', '/OPEN');
      await until(() => app.gone, 3000); // Node only hears of it now.
      const pid = () => +/"hexlite\.exe","(\d+)"/.exec(spawnSync('powershell', ['-NoProfile', '-Command', `Get-Process hexlite -ErrorAction SilentlyContinue | ? Path -eq '${exe}' | % { '"hexlite.exe","' + $_.Id + '"' }`], { encoding: 'utf8' }).stdout)?.[1];
      const again = pid();
      check('an update from the app closes it and opens the new one', code === 0 && app.gone && again && again != app.pid, [code, app.gone, again]);
      if (again) { app = { get gone() { try { process.kill(again, 0); return false } catch { return true } }, kill: () => process.kill(again) }; running.push(app) }
    } else { app = await start(exe); running.push(app) }
    const lol = real && await league(); if (lol) running.push(lol.p);
    if (lol) check('League has something of ours', await lol.holds() == 'My own page,Hexlite: Ahri Mid,My own set,Hexlite: Ahri Mid', await lol.holds());
    if (mode) await sleep(2000); // Its window is up by then.
    check('uninstalling closes hexlite and takes everything back', await remove(dir) && await until(() => app.gone && !fs.existsSync(dir), 3000) && !value(RUN, APP) && !fs.existsSync(shortcut) && reg('query', APPS).status != 0, [app.gone, fs.existsSync(dir), value(RUN, APP)]);
    if (lol) { check("and takes ours, and only ours, out of League", await lol.holds() == 'My own page,My own set', await lol.holds()); lol.p.kill() }

    // The usual folder is also where the settings are.
    fs.rmSync(data, { recursive: true, force: true }); fs.mkdirSync(data, { recursive: true }); fs.writeFileSync(path.join(data, 'settings.txt'), 'mine');
    code = run(now);
    check('installs beside the settings', code === 0 && fs.existsSync(path.join(data, 'hexlite.exe')), code);
    await remove(data);
    check('uninstalling leaves the settings, and only those', await until(() => fs.existsSync(data) && fs.readdirSync(data).join() == 'settings.txt', 3000), fs.existsSync(data) && fs.readdirSync(data));
    check('no copy of the uninstaller stays behind', await until(() => !copies().length, 8000), copies());
  } finally { for (const p of running) if (!p.gone) p.kill(); await sleep(300); clean() }
  console.log(bad ? `${bad} FAILED` : 'ALL PASS');
  process.exit(bad ? 1 : 0);
})().catch(e => { console.error('FAIL', e.message); process.exit(1) });
