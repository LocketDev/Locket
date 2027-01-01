// CLI front-end for `./x.cmd use <command> [args...]`.
// Talks to a persistent `daemon.ts` session on the hidden desktop so each action takes ~0.2-0.4 s.
import fs from 'node:fs';
import path from 'node:path';
import http from 'node:http';
import { spawn, execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { formatAudit, filterMotionFindings } from './check.ts';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(HERE, '../..');
const E2E = path.join(ROOT, 'tools', 'e2e');
const USE_DIR = path.join(ROOT, 'target', 'x', 'use');
const SESSION = path.join(USE_DIR, 'session.json');

interface Session {
  port: number;
  daemonPid: number;
  appPid: number;
  mode: string;
  size: string;
  lcuPort: number | null;
  opggPort: number;
  startedAt: number;
}

function readSession(): Session | null {
  try {
    return JSON.parse(fs.readFileSync(SESSION, 'utf8'));
  } catch {
    return null;
  }
}

function post(port: number, endpoint: string, payload: Record<string, unknown> = {}, timeoutMs = 25000): Promise<{ status: number; json: Record<string, unknown> }> {
  return new Promise((resolve, reject) => {
    const data = JSON.stringify(payload);
    const req = http.request(
      {
        host: '127.0.0.1',
        port,
        path: endpoint,
        method: endpoint === '/status' ? 'GET' : 'POST',
        headers: endpoint === '/status' ? {} : { 'content-type': 'application/json', 'content-length': Buffer.byteLength(data) },
      },
      (res) => {
        let body = '';
        res.on('data', (d) => (body += d));
        res.on('end', () => {
          let json: Record<string, unknown>;
          try {
            json = JSON.parse(body || '{}');
          } catch {
            json = { raw: body };
          }
          resolve({ status: res.statusCode ?? 0, json });
        });
      },
    );
    req.on('error', reject);
    req.setTimeout(timeoutMs, () => req.destroy(new Error('session request timed out')));
    if (endpoint !== '/status') req.write(data);
    req.end();
  });
}

function printResult(res: Record<string, unknown>, opts: { json?: boolean; showControls?: boolean } = {}) {
  if (opts.json) {
    console.log(JSON.stringify(res, null, 2));
    return;
  }
  if (res.error) console.error(`ERR: ${res.error}`);
  const clicked = res.clicked as { key?: string; label?: string; x?: number; y?: number } | undefined;
  if (clicked) console.log(`clicked: ${clicked.key || clicked.label || `${clicked.x},${clicked.y}`} | diff: ${(res.diff as { text?: string })?.text || '-'}${res.deadClick ? ' [DEAD CLICK]' : ''}`);
  const hovered = res.hovered as { key?: string; label?: string; x?: number; y?: number } | undefined;
  if (hovered)
    console.log(
      `hovered: ${hovered.key || hovered.label || `${hovered.x},${hovered.y}`} | cursor: ${(res.pointer as { cursor?: string })?.cursor || 'default'}${res.tooltip ? ` | tip: "${(res.tooltip as { text?: string }).text}"` : ''}`,
    );
  if (res.typed != null) console.log(`typed: "${res.typed}" | diff: ${(res.diff as { text?: string })?.text || '-'}`);
  if (res.key) console.log(`key: ${res.key} | diff: ${(res.diff as { text?: string })?.text || '-'}`);
  if (res.resized) console.log(`resized: ${(res.resized as number[]).join('x')}`);
  if (res.appearance) console.log(`appearance: ${JSON.stringify(res.appearance)}`);
  if (res.snap) console.log(`image: ${res.snap}`);
  if (res.path && !res.snap) console.log(`file: ${res.path}`);
  if (res.viewport) console.log(`viewport: ${(res.viewport as number[]).map(Math.round).join('x')} | ram: ${res.ramMb ?? '?'} MB${res.animating ? ' | animating' : ''}`);
  if (res.audit) console.log(formatAudit(res.audit as Parameters<typeof formatAudit>[0]));
  if (opts.showControls && Array.isArray(res.controls)) {
    const controls = res.controls as { key?: string; role?: string; label?: string; rect: number[]; inView: boolean; selected?: boolean; focused?: boolean }[];
    const visible = controls.filter((c) => c.inView);
    console.log(`controls (${visible.length} in view of ${controls.length}):`);
    for (const c of visible) {
      const tag = c.key ? `[${c.key}]` : `(${c.role})`;
      const sel = c.selected ? ' *' : '';
      const foc = c.focused ? ' [focused]' : '';
      console.log(`  ${tag} ${c.label}${sel}${foc} @ ${c.rect[0]},${c.rect[1]} ${c.rect[2]}x${c.rect[3]}`);
    }
  }
  if (Array.isArray(res.perfWarnings) && res.perfWarnings.length) {
    console.log(`PERF/STDERR (${res.perfWarnings.length}):`);
    for (const w of res.perfWarnings) console.log(`  ! ${w}`);
  }
  if (Array.isArray(res.log) && res.log.length) {
    console.log(`LOG (+${res.log.length}):`);
    for (const l of (res.log as string[]).slice(-8)) console.log(`  ${l}`);
  }
  if (res.lcu) {
    const lcu = res.lcu as { phase?: string; champ?: number; clients?: number; pages?: unknown[] };
    console.log(`lcu ${res.step}: phase=${lcu.phase} champ=${lcu.champ} clients=${lcu.clients} pages=${lcu.pages?.length ?? 0}`);
  }
  if (res.chaos) console.log(`chaos: ${JSON.stringify(res.chaos)}`);
  if (res.marks) {
    const marks = res.marks as { x: number; y: number; w: number; h: number; lit: number }[];
    const oob = (res.outOfBounds || []) as { x: number; y: number; w: number; h: number }[];
    console.log(`overlay (${(res.game as number[])?.join('x')}): ${marks.length} visible marks, ${oob.length} out-of-bounds`);
    for (const m of marks) console.log(`  mark ${m.x},${m.y} ${m.w}x${m.h} lit=${m.lit}`);
    for (const o of oob) console.log(`  ERR out-of-bounds mark ${o.x},${o.y} ${o.w}x${o.h}`);
  }
}

async function cmdStart(args: string[]) {
  const existing = readSession();
  if (existing) {
    try {
      const st = await post(existing.port, '/status', {}, 1500);
      if (st.status === 200) {
        console.log(`use: session already running (mode=${st.json.mode}, pid=${st.json.pid}, ram=${st.json.ramMb} MB). Run "./x.cmd use stop" first.`);
        return;
      }
    } catch {
      fs.rmSync(SESSION, { force: true });
    }
  }

  fs.mkdirSync(USE_DIR, { recursive: true });
  const daemonLog = path.join(USE_DIR, 'daemon.log');
  fs.writeFileSync(daemonLog, '');
  const exe = path.join(ROOT, 'target', 'debug', 'locket.exe');
  if (!fs.existsSync(exe)) {
    console.error(`use: ${exe} not found. Run "./x.cmd use start" via x.cmd (or build first).`);
    process.exit(2);
  }

  const daemonArgs = [path.join(HERE, 'daemon.ts'), '--exe', exe, '--session', SESSION, ...args];
  execFileSync('powershell', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', path.join(HERE, 'launch.ps1'), 'node', ...daemonArgs], { cwd: ROOT, stdio: 'ignore' });

  const deadline = Date.now() + 25000;
  while (Date.now() < deadline) {
    const s = readSession();
    if (s?.port) {
      try {
        const st = await post(s.port, '/status', {}, 2000);
        if (st.status === 200) {
          console.log(`use: started mode=${st.json.mode} size=${st.json.size} pid=${st.json.pid} ram=${st.json.ramMb ?? '?'} MB (port ${s.port})`);
          return;
        }
      } catch {}
    }
    await new Promise((r) => setTimeout(r, 200));
  }
  console.error('use: timed out starting session. See', daemonLog);
  try {
    console.error(fs.readFileSync(daemonLog, 'utf8').slice(-800));
  } catch {}
  process.exit(1);
}

async function cmdFilm(args: string[]) {
  const scene = args[0] || 'locking-play';
  let script = '';
  let size = '960x1000';
  let fps = '60';
  let frames = '72';
  let every = '6';
  let cols = '6';
  let start = '0';
  let name = '';
  for (let i = 1; i < args.length; i++) {
    const a = args[i]!;
    if (a === '--script') script = path.resolve(args[++i]!);
    else if (a === '--size') size = args[++i]!;
    else if (a === '--fps') fps = args[++i]!;
    else if (a === '--frames') frames = args[++i]!;
    else if (a === '--every') every = args[++i]!;
    else if (a === '--cols') cols = args[++i]!;
    else if (a === '--start') start = args[++i]!;
    else if (a === '--name') name = args[++i]!;
    else if (!a.startsWith('--') && !script) script = path.resolve(a);
  }
  fs.mkdirSync(USE_DIR, { recursive: true });
  const tag = (name || `${scene}-${size}`).replace(/[^a-zA-Z0-9._-]/g, '_');
  const strip = path.join(USE_DIR, `film-${tag}.png`);
  const gate = path.join(USE_DIR, `film-${tag}.gate.txt`);
  fs.rmSync(gate, { force: true });

  const exe = path.join(ROOT, 'target', 'debug', 'locket.exe');
  const cliArgs = ['--scene', scene, '--size', size, '--fps', fps, '--frames', frames, '--every', every, '--cols', cols, '--start', start, '--strip', strip];
  if (script) cliArgs.push('--script', script);

  const seed = fs.existsSync(path.join(E2E, 'seed', 'locket', 'patch.txt')) ? path.join(E2E, 'seed') : null;
  const env = {
    ...process.env,
    LOCKET_TEST: '1',
    LOCKET_LEAGUE_DIR: path.join(USE_DIR, 'noleague'),
    RUNE_MOTION_GATE: gate,
    MOTION_GATE_REC: '0',
    ...(seed ? { LOCALAPPDATA: seed } : {}),
  };

  const p = spawn(exe, cliArgs, { env, stdio: ['ignore', 'pipe', 'pipe'] });
  let err = '';
  p.stderr!.on('data', (d) => (err += d));
  const code = await new Promise<number | null>((r) => p.on('close', r));
  if (code !== 0) {
    console.error(`film failed (exit ${code}):\n${err}`);
    process.exit(code ?? 1);
  }
  const allow = JSON.parse(fs.readFileSync(path.join(HERE, 'motion-allow.json'), 'utf8'));
  const report = fs.existsSync(gate) ? fs.readFileSync(gate, 'utf8') : '';
  const { unexpected, allowed } = filterMotionFindings(report, allow, scene);
  console.log(`image: ${strip}`);
  console.log(`motion gate: ${unexpected.length} unexpected, ${allowed.length} allowed`);
  for (const f of unexpected) console.log(`  FIND [${f.kind}] @${f.frame} ${f.path} ${f.detail}`);
  if (unexpected.length) process.exit(1);
}

function printHelp() {
  console.log(`Usage: ./x.cmd use <command> [options]
  start [--mode demo|lcu|game] [--matchup mid:Ahri:Zed] [--step locked] [--size 960x1000] [--theme 0..5] [--fresh]
  status
  look [--snap name] [--no-a11y] [--json]
  click <key-or-label> [--snap name] [--right] [--allow-destructive]
  hover <key-or-label> [--snap name]
  type <text> [--snap name]
  key <Escape|Enter|Tab|Backspace|1|2|3|...> [--snap name]
  back [--snap name]
  scroll <dy> [--snap name]
  resize <WxH> [--snap name]
  appearance [--reduce-motion true|false] [--text-scale 1.25] [--snap name]
  lcu <step>              (fake.ts /_do/<step>, e.g. select, hover?c=103, foe?c=238, lock, swap?pos=mid, timer?ms=15000)
  chaos <query>           (opgg.ts /_chaos?<query>, e.g. delay=3000, fail=503, off)
  overlay <cmd> [args]    (game mode: open W H | scale 0.6732 | window-mode 0|2 | tab on|off | front | order | shot name [bg])
  save-repro [name]       (saves a Rune .runecap rewind capture)
  film <scene> [--script file.json] [--size 960x1000] [--frames 72] [--fps 60] [--every 6] [--cols 6]
  sweep [--filter pat] [--sizes 640x720,960x1000,1920x1040] [--all-themes] [--reduced-motion] [--motion]
  stop`);
}

async function main() {
  const [cmd, ...rest] = process.argv.slice(2);
  if (!cmd || cmd === 'help' || cmd === '--help' || cmd === '-h') return printHelp();
  if (cmd === 'start') return cmdStart(rest);
  if (cmd === 'film') return cmdFilm(rest);
  if (cmd === 'sweep') {
    const r = spawn('node', [path.join(HERE, 'sweep.ts'), ...rest], { stdio: 'inherit' });
    return process.exit(await new Promise<number | null>((ok) => r.on('close', ok)) ?? 0);
  }

  const s = readSession();
  if (!s?.port) {
    console.error('use: no active session. Run "./x.cmd use start" first.');
    process.exit(1);
  }

  const jsonFlag = rest.includes('--json');
  const flagVal = (name: string) => {
    const idx = rest.indexOf(name);
    return idx >= 0 ? rest[idx + 1] : undefined;
  };
  const positional: string[] = [];
  for (let i = 0; i < rest.length; i++) {
    if (rest[i]!.startsWith('--')) {
      if (['--snap', '--reduce-motion', '--text-scale', '--scheme', '--timeout'].includes(rest[i]!)) i++;
      continue;
    }
    positional.push(rest[i]!);
  }

  let res: Record<string, unknown>;
  if (cmd === 'status') {
    res = (await post(s.port, '/status')).json;
    console.log(jsonFlag ? JSON.stringify(res, null, 2) : `use: mode=${res.mode} size=${res.size} pid=${res.pid} ram=${res.ramMb ?? '?'} MB uptime=${Math.round(((res.uptimeMs as number) || 0) / 1000)}s stderr=${res.stderrCount}`);
    return;
  }
  if (cmd === 'stop') {
    try {
      await post(s.port, '/stop', {}, 5000);
    } catch {}
    fs.rmSync(SESSION, { force: true });
    console.log('use: stopped');
    return;
  }
  if (cmd === 'look') {
    res = (await post(s.port, '/look', { snap: flagVal('--snap'), a11y: !rest.includes('--no-a11y') })).json;
    printResult(res, { json: jsonFlag, showControls: true });
    return;
  }
  if (cmd === 'click') {
    const target = positional.join(' ');
    res = (await post(s.port, '/click', { target, snap: flagVal('--snap'), right: rest.includes('--right'), allowDestructive: rest.includes('--allow-destructive'), a11y: rest.includes('--a11y') })).json;
    printResult(res, { json: jsonFlag });
    return;
  }
  if (cmd === 'hover') {
    res = (await post(s.port, '/hover', { target: positional.join(' '), snap: flagVal('--snap') })).json;
    printResult(res, { json: jsonFlag });
    return;
  }
  if (cmd === 'type') {
    res = (await post(s.port, '/type', { text: positional.join(' '), snap: flagVal('--snap') })).json;
    printResult(res, { json: jsonFlag });
    return;
  }
  if (cmd === 'key') {
    res = (await post(s.port, '/key', { name: positional[0] || '', snap: flagVal('--snap') })).json;
    printResult(res, { json: jsonFlag });
    return;
  }
  if (cmd === 'back') {
    res = (await post(s.port, '/back', { snap: flagVal('--snap') })).json;
    printResult(res, { json: jsonFlag });
    return;
  }
  if (cmd === 'scroll') {
    res = (await post(s.port, '/scroll', { dy: Number(positional[0] ?? -300), snap: flagVal('--snap') })).json;
    printResult(res, { json: jsonFlag });
    return;
  }
  if (cmd === 'resize') {
    const m = String(positional[0] || '').match(/^(\d{3,4})x(\d{3,4})$/);
    if (!m) {
      console.error('use resize: expected WxH, e.g. 640x720');
      process.exit(2);
    }
    res = (await post(s.port, '/resize', { width: Number(m[1]), height: Number(m[2]), snap: flagVal('--snap') })).json;
    printResult(res, { json: jsonFlag });
    return;
  }
  if (cmd === 'appearance') {
    const payload: Record<string, unknown> = { snap: flagVal('--snap') };
    const rm = flagVal('--reduce-motion');
    if (rm != null) payload.reduceMotion = rm === 'true' || rm === '1';
    const ts = flagVal('--text-scale');
    if (ts != null) payload.textScale = Number(ts);
    const sc = flagVal('--scheme');
    if (sc) payload.scheme = sc;
    res = (await post(s.port, '/appearance', payload)).json;
    printResult(res, { json: jsonFlag });
    return;
  }
  if (cmd === 'save-repro') {
    res = (await post(s.port, '/save-repro', { name: positional[0] })).json;
    printResult(res, { json: jsonFlag });
    return;
  }
  if (cmd === 'lcu') {
    res = (await post(s.port, '/lcu', { step: positional.join(' ') || 'state' })).json;
    printResult(res, { json: jsonFlag });
    return;
  }
  if (cmd === 'chaos') {
    res = (await post(s.port, '/chaos', { query: positional.join('&') || 'off' })).json;
    printResult(res, { json: jsonFlag });
    return;
  }
  if (cmd === 'overlay') {
    res = (await post(s.port, '/overlay', { cmd: positional[0] || 'order', args: positional.slice(1) })).json;
    printResult(res, { json: jsonFlag });
    return;
  }
  console.error(`use: unknown command "${cmd}"`);
  printHelp();
  process.exit(2);
}

main().catch((e) => {
  console.error('use error:', (e as Error).message || e);
  process.exit(1);
});
