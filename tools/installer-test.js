// Packs the installer and really installs, updates and uninstalls with it, silently and as "locket-test", so the
// player's own Locket, its settings and its startup entry are never touched. About 20 s.
//   node tools/installer-test.js target/debug/installer.exe                                with a stand-in for Locket
//   node tools/installer-test.js target/release/installer.exe target/release/locket.exe  with the real one, in the tray, which has to quit when asked
// The real one also takes what's ours out of a fake League. Add --open and it has its window up as well, and updates as the app does. Do that on the hidden desktop:
//   powershell -File tools/e2e/hidden.ps1 node tools/installer-test.js <installer> <locket> --open
// Add --window, there too, and it goes through the installer's own window with a mouse as well: that's what players see. Its picture is target/x/installer-window.png.
const fs = require('fs'), os = require('os'), path = require('path'), https = require('https'), { spawn, spawnSync, execFile, execFileSync } = require('child_process');
const said = process.argv.slice(2), [stub, real] = said.filter(a => !a.startsWith('--')).map(a => path.resolve(a)), mode = said.find(a => a == '--open'), byHand = said.includes('--window');
if (!stub) { console.error('name the installer'); process.exit(1) }
process.chdir(path.join(__dirname, '..'));
const APP = 'locket-test', out = path.resolve('target/x/installer'), dir = path.join(out, 'a folder'), home = path.join(out, 'home'), data = path.join(home, APP);
const env = { ...process.env, LOCKET_TEST: '1', LOCALAPPDATA: home, LOCKET_LEAGUE_DIR: path.join(out, 'League') };

const LIST = `HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\${APP}`, RUN = 'HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run', APPS = `HKCU\\Software\\${APP}`;
const reg = (...a) => spawnSync('reg', a, { encoding: 'utf8' });
const value = (key, name) => /REG_\w+\s+(.*)/.exec(reg('query', key, '/v', name).stdout)?.[1].trim();
const shortcut = path.join(process.env.APPDATA, `Microsoft/Windows/Start Menu/Programs/${APP}.lnk`);
const sleep = ms => new Promise(r => setTimeout(r, ms));
const until = async (f, ms = 20000) => { const from = Date.now(); while (!f() && Date.now() - from < ms) await sleep(100); return f() };
let bad = 0;
const check = (name, ok, got) => { console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : JSON.stringify(got) ?? ''); if (!ok) bad++ };

const payload = real || path.join(process.env.SystemRoot, 'System32/whoami.exe');
const pack = (v, to = path.join(out, v, 'locket.exe')) => new Promise((ok, no) => execFile('powershell', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', 'tools/pack.ps1', stub, payload, v, to], (e, said, err) => e ? no(Error(said + err)) : ok(to)));
// stdio: 'ignore' so a child launched by /OPEN (or the uninstaller's Temp copy) doesn't hold stdout/stderr pipes open until timeout.
const run = (exe, to, ...more) => spawnSync(exe, ['/S', ...more, ...(to ? [`/D=${to}`] : [])], { env, stdio: 'ignore', timeout: 60000 }).status;
// winget looks for the entry as soon as the uninstaller ends, so it's gone by then. Its own file goes a moment later, by the copy in Temp.
const remove = async from => {
  const { status } = spawnSync(path.join(from, 'Uninstall.exe'), ['/S'], { env, stdio: 'ignore', timeout: 60000 }), listed = reg('query', LIST).status == 0;
  check('the uninstaller ends once Locket is off the apps list', status === 0 && !listed, [status, listed]);
  return until(() => !fs.existsSync(path.join(from, 'Uninstall.exe')));
};

const copies = () => fs.readdirSync(os.tmpdir()).filter(f => f.startsWith(`${APP}-uninstall-`));
/** The League client of tools/e2e, with a rune page and an item set of ours beside the player's own. */
const league = async () => {
  fs.mkdirSync(path.join(out, 'League'), { recursive: true });
  // Its own certificate, as in tools/e2e/kit.ts: that one isn't in git, so GitHub doesn't have it.
  execFileSync('openssl', ['req', '-x509', '-newkey', 'rsa:2048', '-nodes', '-days', '2', '-subj', '/CN=127.0.0.1', '-keyout', 'key.pem', '-out', 'cert.pem'], { cwd: out, stdio: 'ignore', env: { ...process.env, MSYS_NO_PATHCONV: '1', PATH: `${process.env.PATH};C:\\Program Files\\Git\\usr\\bin;C:\\Program Files\\Git\\mingw64\\bin` } });
  const p = spawn(process.execPath, [path.resolve('tools/e2e/fake.ts')], { cwd: out, stdio: 'ignore' }), at = path.join(out, 'League/lockfile');
  await until(() => fs.existsSync(at));
  const [, , port, pass] = fs.readFileSync(at, 'utf8').split(':');
  const ask = (method, url, body) => new Promise((ok, no) => { const q = https.request({ host: '127.0.0.1', port, path: url, method, rejectUnauthorized: false, auth: `riot:${pass}`, timeout: 15000 }, r => { let b = ''; r.on('data', d => b += d).on('end', () => ok(b && JSON.parse(b))) }); q.on('timeout', () => q.destroy(Error('timeout'))); q.on('error', no); q.end(body && JSON.stringify(body)) });
  await ask('POST', '/lol-perks/v1/pages', { name: 'Locket: Ahri Mid', selectedPerkIds: [] });
  await ask('PUT', '/lol-item-sets/v1/item-sets/42/sets', { itemSets: [{ title: 'My own set' }, { title: 'Locket: Ahri Mid' }] });
  return { p, holds: async () => { const s = await ask('GET', '/_do/state'); return [...s.pages.map(p => p.name), ...s.sets.itemSets.map(s => s.title)].join() } };
};

const signal = `Local\\${APP}-quit`;
/** Locket, or without `exe` or the real one something that waits for the same event. Comes back once it's there. */
const start = async (exe, how = '--tray') => {
  const p = real && exe ? spawn(exe, [how], { env, stdio: 'ignore' })
    : spawn('powershell', ['-NoProfile', '-Command', `$e=New-Object Threading.EventWaitHandle($false,'ManualReset','${signal}');[void]$e.WaitOne(60000)`], { stdio: 'ignore' });
  execFileSync('powershell', ['-NoProfile', '-Command', `$e=$null;foreach($i in 1..100){if([Threading.EventWaitHandle]::TryOpenExisting('${signal}',[ref]$e)){exit 0};Start-Sleep -Milliseconds 100};exit 1`]);
  p.on('exit', () => p.gone = true);
  return p;
};

/** Everything a player does in the installer's window: install, the switch, an older one, an update while Locket is open, and removing it. */
const hand = async (now, old, running) => {
  const p = spawn('powershell', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', 'tools/e2e/stage.ps1'], { stdio: ['pipe', 'pipe', 'inherit'] }), waiting = [];
  running.push(p);
  require('readline').createInterface({ input: p.stdout }).on('line', l => { let v; try { v = JSON.parse(l) } catch { return } waiting.shift()?.(v) });
  const next = () => new Promise(r => waiting.push(r)), ready = next();
  const eyes = async (...c) => { await ready; const v = next(); p.stdin.write(c.join('|') + '\n'); return v };
  /** What the window says, once its main button starts with this. */
  const says = async (go, ms = 20000) => { const from = Date.now(); let s; do { s = await eyes('say'); if (s?.[1].startsWith(go)) return s; await sleep(100) } while (Date.now() - from < ms); return s };
  const show = (file, ...a) => { const w = spawn(file, a, { env, stdio: ['ignore', 'pipe', 'ignore'] }); w.said = ''; w.stdout.on('data', d => w.said += d); w.on('exit', c => { w.gone = true; w.code = c }); running.push(w); return w };
  const at = path.join(out, 'by hand'), exe = path.join(at, 'locket.exe'), whole = () => fs.existsSync(exe) && fs.readFileSync(exe).equals(fs.readFileSync(payload));

  let w = show(now, `/D=${at}`), s = await says('Open Locket');
  const [pic] = await eyes('shot', path.resolve('target/x/installer-window.png')), lit = pic ? pic.lit / pic.w / pic.h : 0;
  check('window: it installs by itself, and is drawn', s?.[0] == 'Locket installer' && s[1].startsWith('Open Locket') && s[2] == 'Start with League, off' && whole() && lit > 0.2 && lit < 0.95, [s, pic]);
  await eyes('press', 3);
  check('window: the switch starts it with Windows', await until(() => value(RUN, APP) == `"${exe}" --tray`, 3000), value(RUN, APP));
  await eyes('press', 3);
  check('window: and no longer', await until(() => !value(RUN, APP), 3000), value(RUN, APP));
  await eyes('press', 2);
  check('window: closed, it ends and leaves Locket there', await until(() => w.gone, 8000) && w.code === 0 && whole() && fs.existsSync(shortcut), [w.gone, w.code]);

  w = show(old); s = await says('Go back,');
  check('window: an older one asks', s?.[1] == 'Go back, Go back to 0.9.0?, You have a newer one, 0.10.0', s);
  await eyes('press', 2);
  check('window: and closed, changes nothing', await until(() => w.gone, 8000) && value(LIST, 'DisplayVersion') == '0.10.0' && whole() && !fs.existsSync(path.join(at, 'locket.new')), [w.gone, value(LIST, 'DisplayVersion')]);

  // An update that fails. In Locket's place is a copy of cmd, which writes its folder each time it's opened, and something holds the file.
  const opened = w => w.said.split(`${at}>`).length - 1, asked = async (file, ...a) => { const w = show(file, ...a); await says('Update,'); return w };
  const stuck = async () => { const app = await start(null); running.push(app); return app };
  fs.copyFileSync(path.join(process.env.SystemRoot, 'System32/cmd.exe'), exe);
  const held = spawn('powershell', ['-NoProfile', '-Command', `$f=[IO.File]::Open($env:HELD,'Open','Read','ReadWrite');'held';[void][Console]::In.ReadLine()`], { env: { ...process.env, HELD: exe }, stdio: ['pipe', 'pipe', 'ignore'] });
  held.on('exit', () => held.gone = true); running.push(held);
  await new Promise(r => held.stdout.once('data', r));

  let was = await stuck();
  w = await asked(now); await eyes('press', 1); s = await says('Try again,');
  check('window: an update that fails says so, and opens nothing yet', s?.[1] == 'Try again, Update to 0.10.0, Windows still holds the old one' && was.gone && !opened(w), [s, was.gone, w.said]);
  await eyes('press', 2); await until(() => w.gone, 8000); await sleep(1000);
  check('window: closed after that, it opens the Locket it closed, once', w.gone && w.code === 0 && opened(w) == 1 && !fs.existsSync(path.join(at, 'locket.new')), [w.gone, w.code, w.said]);

  was = await stuck();
  w = await asked(now); await eyes('press', 1); await says('Try again,');
  await eyes('press', 1); await says('Updating,'); await eyes('press', 2);
  await until(() => w.gone, 15000); await sleep(1000);
  check('window: also when closed during another try', w.gone && was.gone && opened(w) == 1, [w.gone, was.gone, w.said]);

  was = await stuck();
  w = await asked(path.join(out, 'half.exe')); await eyes('press', 1); s = await says('Try again,');
  await eyes('press', 2); await until(() => w.gone, 8000); await sleep(1000);
  check("window: a Locket it didn't close isn't opened again", s?.[1].startsWith('Try again,') && w.gone && !was.gone && !opened(w), [s, w.gone, was.gone, w.said]);
  was.kill(); held.stdin.end(); await until(() => was.gone && held.gone, 5000);
  fs.copyFileSync(payload, exe);

  const app = await start(exe); running.push(app);
  w = show(now); s = await says('Update,'); await sleep(500);
  check('window: with Locket open it asks first', s?.[1] == 'Update, Update to 0.10.0, Locket closes and opens again' && !app.gone, [s, app.gone]);
  await eyes('press', 1);
  check('window: then closes it, updates and goes by itself', await until(() => app.gone && w.gone, 15000) && w.code === 0 && whole(), [app.gone, w.gone, w.code]);

  if (real) await sleep(2000); // It's opened again: its window is up by then.
  show(path.join(at, 'Uninstall.exe')); s = await says('Remove,');
  check('window: removing asks first', s?.[0] == 'Remove Locket' && s[2] == 'Keep my settings, on' && whole(), s);
  await eyes('press', 1);
  s = await says('Close, Removed', 30000);
  check('window: and then removes it', s?.[1].startsWith('Close, Removed') && !fs.existsSync(at) && reg('query', LIST).status != 0 && !fs.existsSync(shortcut) && fs.existsSync(path.join(data, 'settings.txt')), s);
  await eyes('press', 2);
  check('window: no copy of the uninstaller stays behind', await until(() => !copies().length, 10000), copies());
};

const clean = () => { for (const k of [LIST, APPS]) reg('delete', k, '/f'); reg('delete', RUN, '/v', APP, '/f'); fs.rmSync(shortcut, { force: true }); fs.rmSync(out, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 }) };
(async () => {
  clean(); fs.mkdirSync(home, { recursive: true });
  const [now, old] = await Promise.all([pack('0.10.0'), pack('0.9.0')]), exe = path.join(dir, 'locket.exe'), running = [];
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
    check('an update closes Locket and lands in the same folder', code === 0 && await until(() => app.gone, 3000) && value(APPS, 'InstallDir') == dir && !fs.existsSync(path.join(dir, 'locket.new')), [code, app.gone, value(APPS, 'InstallDir')]);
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
      const pid = () => +/"locket\.exe","(\d+)"/.exec(spawnSync('powershell', ['-NoProfile', '-Command', `Get-Process locket -ErrorAction SilentlyContinue | ? Path -eq '${exe}' | % { '"locket.exe","' + $_.Id + '"' }`], { encoding: 'utf8' }).stdout)?.[1];
      const again = pid();
      check('an update from the app closes it and opens the new one', code === 0 && app.gone && again && again != app.pid, [code, app.gone, again]);
      if (again) { app = { get gone() { try { process.kill(again, 0); return false } catch { return true } }, kill: () => process.kill(again) }; running.push(app) }
    } else { app = await start(exe); running.push(app) }
    const lol = real && await league(); if (lol) running.push(lol.p);
    if (lol) check('League has something of ours', await lol.holds() == 'My own page,Locket: Ahri Mid,My own set,Locket: Ahri Mid', await lol.holds());
    if (mode) await sleep(2000); // Its window is up by then.
    check('uninstalling closes Locket and takes everything back', await remove(dir) && await until(() => app.gone && !fs.existsSync(dir), 3000) && !value(RUN, APP) && !fs.existsSync(shortcut) && reg('query', APPS).status != 0, [app.gone, fs.existsSync(dir), value(RUN, APP)]);
    if (lol) { check("and takes ours, and only ours, out of League", await lol.holds() == 'My own page,My own set', await lol.holds()); lol.p.kill() }

    // The usual folder is also where the settings are.
    fs.rmSync(data, { recursive: true, force: true }); fs.mkdirSync(data, { recursive: true }); fs.writeFileSync(path.join(data, 'settings.txt'), 'mine');
    code = run(now);
    check('installs beside the settings', code === 0 && fs.existsSync(path.join(data, 'locket.exe')), code);
    await remove(data);
    check('uninstalling leaves the settings, and only those', await until(() => fs.existsSync(data) && fs.readdirSync(data).join() == 'settings.txt', 3000), fs.existsSync(data) && fs.readdirSync(data));
    check('no copy of the uninstaller stays behind', await until(() => !copies().length, 8000), copies());
    if (byHand) await hand(now, old, running);
  } finally { for (const p of running) if (!p.gone) p.kill(); await sleep(300); clean() }
  console.log(bad ? `${bad} FAILED` : 'ALL PASS');
  process.exit(bad ? 1 : 0);
})().catch(e => { console.error('FAIL', e.message); process.exit(1) });
