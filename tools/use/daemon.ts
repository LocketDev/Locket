// Persistent interactive session daemon for `./x.cmd use`.
// Runs inside `tools/e2e/hidden.ps1` on the hidden desktop so Locket never steals focus or clutters the user's screen.
// Exposes a loopback JSON HTTP API whose port is written to `target/x/use/session.json`.
import fs from 'node:fs';
import path from 'node:path';
import http from 'node:http';
import https from 'node:https';
import readline from 'node:readline';
import { spawn, execFile, execSync, execFileSync, type ChildProcess } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { auditTree, summarizeDiff } from './check.ts';
import { fetchNames } from '../e2e/league.ts';
import type { FakeState, SavedMode, StageWindow, TreeElement, TreePayload } from '../e2e/types.ts';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(HERE, '../..');
const E2E = path.join(ROOT, 'tools', 'e2e');
const USE_DIR = path.join(ROOT, 'target', 'x', 'use');

export const KEY_ALIAS: Record<string, string> = {
  esc: 'Escape',
  escape: 'Escape',
  enter: 'Enter',
  return: 'Enter',
  backspace: 'Backspace',
  bs: 'Backspace',
  delete: 'Delete',
  del: 'Delete',
  insert: 'Insert',
  ins: 'Insert',
  home: 'Home',
  end: 'End',
  pageup: 'PageUp',
  pgup: 'PageUp',
  pagedown: 'PageDown',
  pgdn: 'PageDown',
  tab: 'Tab',
  space: ' ',
  up: 'Up',
  arrowup: 'Up',
  down: 'Down',
  arrowdown: 'Down',
  left: 'Left',
  arrowleft: 'Left',
  right: 'Right',
  arrowright: 'Right',
  back: 'BrowserBack',
  browserback: 'BrowserBack',
  forward: 'BrowserForward',
  browserforward: 'BrowserForward',
};

/** Maps user-friendly key aliases to the exact case-sensitive names Rune's key table accepts. */
export function normalizeKeyName(raw: string): string {
  const s = String(raw || '');
  return KEY_ALIAS[s.toLowerCase()] ?? s;
}

/**
 * Ratio converting Rune view-point coordinates (`tree.elements[].rect`, `tree.viewport`) into
 * Rune script window-point coordinates (`Pos::Xy` divides by `rt.zoom()`).
 * Independent of Windows DPI scaling (`window_scale`), which multiplies `tree.scale` but not
 * `window_viewport / viewport`.
 */
export function viewToWindowScale(
  tree: Pick<TreePayload, 'viewport' | 'scale'>,
  windowSize?: readonly [number, number] | null,
  osScale?: number,
): number {
  const vw = tree.viewport?.[0];
  const vh = tree.viewport?.[1];
  if (windowSize && vw && vh && vw > 0 && vh > 0) {
    const zx = windowSize[0] / vw;
    const zy = windowSize[1] / vh;
    if (Number.isFinite(zx) && Number.isFinite(zy) && zx > 0 && zy > 0) {
      return Math.abs(zx - zy) < 0.02 ? (zx + zy) / 2 : Math.min(zx, zy);
    }
  }
  if (typeof tree.scale === 'number' && tree.scale > 0) {
    const dpi = osScale && osScale > 0 ? osScale : 1;
    return tree.scale / dpi;
  }
  return 1;
}

/**
 * Builds a Rune `input` pointer event (`click` or `move`).
 * Prefers `key: matched.path` for resolved elements so Rune targets `rt.find_shown(path)` in
 * view points directly without any DPI/zoom conversion; converts explicit `(x, y)` view-point
 * coordinates to window points using `zoom`.
 */
export function buildPointerEvent(
  type: 'click' | 'move',
  opts: { matched?: Pick<TreeElement, 'path' | 'key' | 'rect'> | null; x?: number; y?: number; right?: boolean },
  zoom: number,
): Record<string, unknown> {
  const ev: Record<string, unknown> = { t: 0, type };
  if (opts.x == null || opts.y == null) {
    if (opts.matched?.path) {
      ev.key = opts.matched.path;
    } else if (opts.matched?.rect) {
      const r = opts.matched.rect;
      ev.x = (r[0]! + r[2]! / 2) * zoom;
      ev.y = (r[1]! + r[3]! / 2) * zoom;
    }
  } else {
    ev.x = opts.x * zoom;
    ev.y = opts.y * zoom;
  }
  if (type === 'click' && opts.right) ev.button = 'secondary';
  return ev;
}

/**
 * Resolves a sanitized output file path inside `dir` and removes any pre-existing file there so
 * Rune's guarded file writer (`snap`, `capture.save`) can reuse a picture or repro name cleanly.
 */
export function prepareOutputPath(dir: string, rawName: string, ext: string): string {
  const cleaned = String(rawName || '').replace(/[^a-zA-Z0-9._-]/g, '_').replace(/^\.+/, '');
  const base = cleaned || `out-${Date.now()}`;
  const file = base.toLowerCase().endsWith(ext.toLowerCase()) ? base : `${base}${ext}`;
  const outPath = path.join(dir, file);
  fs.mkdirSync(dir, { recursive: true });
  fs.rmSync(outPath, { force: true });
  return outPath;
}

export function validateSavedMode(raw: unknown): SavedMode {
  if (raw === 'none' || raw === 'fresh' || raw === 'old') return raw;
  throw new Error(`saved is none, fresh or old, not "${raw}"`);
}

/** What Locket downloaded and how its window is. Anything else in its folder is what it knows of the player and the builds. */
const KEPT_FILES = /^(patch\.txt|icons|window\.json|settings\.json|\d+\.\d+(\.\d+)?)$/;

/**
 * Makes Locket's folder that of a player with no builds saved, or with those of `answers` (the recorded OP.GG answers)
 * as it would have saved them: `<unix time> <patch>\n<answer>`. Returns their names.
 */
export function seedSavedBuilds(home: string, mode: SavedMode, answers: string, now = Math.floor(Date.now() / 1000)): string[] {
  for (const f of fs.readdirSync(home)) if (!KEPT_FILES.test(f)) fs.rmSync(path.join(home, f), { recursive: true, force: true });
  if (mode === 'none') return [];
  const patch = fs.readFileSync(path.join(home, 'patch.txt'), 'utf8').trim();
  const champions = (JSON.parse(fs.readFileSync(path.join(home, patch, 'champion.json'), 'utf8')) as { data: Record<string, { key: string }> }).data;
  const ids = new Map(Object.entries(champions).map(([name, c]) => [name.toUpperCase(), c.key]));
  const at = mode === 'fresh' ? now : now - 3 * 86400;
  const names: string[] = [];
  fs.mkdirSync(path.join(home, 'builds'));
  for (const [asked, a] of Object.entries(JSON.parse(fs.readFileSync(answers, 'utf8')) as Record<string, { text?: string }>)) {
    // Which lane a champion is played in is asked for in the same way; only a build has runes.
    if (!asked.startsWith('lol_get_champion_analysis ') || !a.text?.includes('Runes(')) continue;
    const q = JSON.parse(asked.slice(asked.indexOf('{'))) as { champion: string; game_mode: string; position: string; tier?: string };
    const id = ids.get(q.champion.replace(/[^A-Z]/g, ''));
    if (!id) throw new Error(`no champion is called ${q.champion}`);
    const name = `${q.game_mode}-${id}-${q.position}-${q.tier ?? 'emerald_plus'}.txt`;
    fs.writeFileSync(path.join(home, 'builds', name), `${at} ${patch}\n${a.text}`);
    names.push(name);
  }
  return names;
}

/** Whether what `tasklist /FO CSV /NH` says has a League game in it. The client is another program. */
export function isLeagueGameRunning(tasklist: string): boolean {
  return /^"League of Legends\.exe"/im.test(tasklist);
}

/** Calls back with whether a League game is running on this PC. */
export function askForGame(then: (running: boolean) => void) {
  execFile('tasklist', ['/FI', 'IMAGENAME eq League of Legends.exe', '/FO', 'CSV', '/NH'], { encoding: 'utf8', timeout: 4000, windowsHide: true }, (_, out) => then(isLeagueGameRunning(out || '')));
}

interface DaemonOptions {
  exe: string;
  mode: string;
  matchup: string;
  step: string;
  size: string;
  theme: number | null;
  fresh: boolean;
  session: string;
}

function parseArgs(argv: string[]): DaemonOptions {
  const opts: DaemonOptions = {
    exe: path.join(ROOT, 'target', 'debug', 'locket.exe'),
    mode: 'demo',
    matchup: '',
    step: '',
    size: '960x1000',
    theme: null,
    fresh: false,
    session: path.join(USE_DIR, 'session.json'),
  };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i]!;
    if (a === '--exe') opts.exe = path.resolve(argv[++i]!);
    else if (a === '--mode') opts.mode = argv[++i] || 'demo';
    else if (a === '--matchup') opts.matchup = argv[++i] || '';
    else if (a === '--step') opts.step = argv[++i] || '';
    else if (a === '--size') opts.size = argv[++i] || '960x1000';
    else if (a === '--theme') opts.theme = Number(argv[++i]);
    else if (a === '--fresh') opts.fresh = true;
    else if (a === '--session') opts.session = path.resolve(argv[++i]!);
  }
  return opts;
}

function findSeed(): string | null {
  const local = path.join(E2E, 'seed');
  if (fs.existsSync(path.join(local, 'locket', 'patch.txt'))) return local;
  try {
    const common = execFileSync('git', ['rev-parse', '--git-common-dir'], { cwd: ROOT }).toString().trim();
    const mainSeed = path.join(path.dirname(path.resolve(ROOT, common)), 'tools', 'e2e', 'seed');
    if (fs.existsSync(path.join(mainSeed, 'locket', 'patch.txt'))) return mainSeed;
  } catch {}
  return null;
}

function parseSize(s: string): [number, number] {
  const m = String(s || '').match(/^(\d{3,4})x(\d{3,4})$/);
  return m ? [Number(m[1]), Number(m[2])] : [960, 1000];
}

function readRamMb(pid: number | undefined): number | null {
  if (!pid) return null;
  try {
    const out = execFileSync('tasklist', ['/FI', `PID eq ${pid}`, '/FO', 'CSV', '/NH'], { encoding: 'utf8', timeout: 2000 });
    const m = out.match(/"([\d,\.\s]+)\s*K"/i);
    if (!m) return null;
    const kb = Number(m[1]!.replace(/[^\d]/g, ''));
    return Number.isFinite(kb) ? Math.round((kb / 1024) * 10) / 10 : null;
  } catch {
    return null;
  }
}

function httpGetJson(port: number, reqPath: string, useHttps = false): Promise<{ status: number; body: unknown }> {
  return new Promise((resolve, reject) => {
    const mod = useHttps ? https : http;
    const req = mod.get({ host: '127.0.0.1', port, path: reqPath, rejectUnauthorized: false, agent: false }, (res) => {
      let body = '';
      res.on('data', (d) => (body += d));
      res.on('end', () => {
        try {
          resolve({ status: res.statusCode ?? 0, body: JSON.parse(body || 'null') });
        } catch {
          resolve({ status: res.statusCode ?? 0, body });
        }
      });
    });
    req.on('error', reject);
    req.setTimeout(15000, () => req.destroy(new Error('timeout')));
  });
}

async function waitFileNum(file: string, timeoutMs = 15000): Promise<number> {
  const end = Date.now() + timeoutMs;
  while (Date.now() < end) {
    try {
      const n = Number(fs.readFileSync(file, 'utf8').trim());
      if (n > 0) return n;
    } catch {}
    await new Promise((r) => setTimeout(r, 80));
  }
  throw new Error(`timed out waiting for ${file}`);
}

function ensureCert(dir: string) {
  const key = path.join(dir, 'key.pem');
  const cert = path.join(dir, 'cert.pem');
  if (fs.existsSync(key) && fs.existsSync(cert)) return;
  const e2eKey = path.join(E2E, 'key.pem');
  const e2eCert = path.join(E2E, 'cert.pem');
  if (fs.existsSync(e2eKey) && fs.existsSync(e2eCert)) {
    fs.copyFileSync(e2eKey, key);
    fs.copyFileSync(e2eCert, cert);
    return;
  }
  execSync('openssl req -x509 -newkey rsa:2048 -nodes -days 3650 -subj "/CN=127.0.0.1" -keyout key.pem -out cert.pem', {
    cwd: dir,
    stdio: 'ignore',
    env: { ...process.env, MSYS_NO_PATHCONV: '1', PATH: process.env.PATH + ';C:\\Program Files\\Git\\usr\\bin;C:\\Program Files\\Git\\mingw64\\bin' },
  });
}

interface StageHandle {
  p: ChildProcess;
  call: (...cmd: (string | number)[]) => Promise<unknown>;
}

async function startStage(cwd: string): Promise<StageHandle> {
  const p = spawn('powershell', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', path.join(E2E, 'stage.ps1')], { cwd, stdio: ['pipe', 'pipe', 'pipe'] });
  const waiting: ((v: unknown) => void)[] = [];
  const said: unknown[] = [];
  readline.createInterface({ input: p.stdout! }).on('line', (l) => {
    let v: unknown;
    try {
      v = JSON.parse(l);
    } catch {
      return;
    }
    if (waiting.length) waiting.shift()!(v);
    else said.push(v);
  });
  const next = () => (said.length ? Promise.resolve(said.shift()) : new Promise((r) => waiting.push(r))) as Promise<unknown>;
  await next(); // "ready"
  const call = async (...cmd: (string | number)[]) => {
    p.stdin!.write(cmd.join('|') + '\n');
    const v = (await next()) as { error?: string };
    if (v && v.error) throw new Error(`${cmd[0]}: ${v.error}`);
    return v;
  };
  return { p, call };
}

interface ControlInfo {
  key: string | null;
  role?: string;
  label: string;
  rect: number[];
  inView: boolean;
  selected: boolean;
  focused: boolean;
}

function summarizeControls(tree: TreePayload): ControlInfo[] {
  const seen: ControlInfo[] = [];
  const [vw, vh] = tree?.viewport || [0, 0];
  for (const e of tree?.elements || []) {
    if (e.exiting || (e.opacity ?? 1) <= 0.05) continue;
    const isCtl = ['button', 'link', 'switch', 'textbox', 'tab'].includes(e.role || '') || e.focusable;
    if (!isCtl) continue;
    if (['rune-caption-minimize', 'rune-caption-maximize', 'rune-caption-close'].includes(e.key || '')) continue;
    const r = e.rect || [0, 0, 0, 0];
    if (r[2]! < 1 || r[3]! < 1) continue;
    const inView = r[1]! + r[3]! > 0 && r[1]! < vh! && r[0]! + r[2]! > 0 && r[0]! < vw!;
    seen.push({ key: e.key || null, role: e.role, label: e.label || e.text || '', rect: r.map((n) => Math.round(n)), inView, selected: !!e.itemSelected, focused: !!e.focused });
  }
  return seen;
}

async function main() {
  const opts = parseArgs(process.argv.slice(2));
  const runDir = path.join(USE_DIR, 'run');
  const dataDir = path.join(runDir, 'data');
  const locketHome = path.join(dataDir, 'locket');
  const leagueDir = path.join(runDir, 'League');

  fs.mkdirSync(USE_DIR, { recursive: true });
  fs.rmSync(runDir, { recursive: true, force: true });
  fs.mkdirSync(locketHome, { recursive: true });
  fs.mkdirSync(path.join(leagueDir, 'Config'), { recursive: true });

  const seed = findSeed();
  if (seed) {
    fs.cpSync(seed, dataDir, {
      recursive: true,
      filter: (f) => {
        if (!opts.fresh) return true;
        const rel = f.slice(seed.length);
        return !/[\\/]icons[\\/]/.test(rel) || rel.endsWith('patch.txt');
      },
    });
  }
  // The items too: what to buy is among the first things looked at.
  if (opts.mode !== 'demo' && !fs.existsSync(path.join(locketHome, 'patch.txt'))) await fetchNames(locketHome, ['champion.json', 'summoner.json', 'runesReforged.json', 'item.json']);
  // Demo mode stores its files under data/locket/demo; copy seed patch/icons there too if present.
  if (opts.mode === 'demo' && fs.existsSync(path.join(locketHome, 'patch.txt'))) {
    const demoDir = path.join(locketHome, 'demo');
    fs.mkdirSync(demoDir, { recursive: true });
    for (const entry of fs.readdirSync(locketHome)) {
      if (entry === 'demo') continue;
      const src = path.join(locketHome, entry);
      const dst = path.join(demoDir, entry);
      try {
        fs.cpSync(src, dst, { recursive: true });
      } catch {}
    }
  }

  const writeSettings = () => {
    fs.writeFileSync(path.join(locketHome, 'window.json'), JSON.stringify(parseSize(opts.size)));
    const settings = { show: true, popup: true, ...(opts.theme != null && !Number.isNaN(opts.theme) ? { theme: opts.theme } : {}) };
    fs.writeFileSync(path.join(locketHome, 'settings.json'), JSON.stringify(settings));
  };
  writeSettings();

  let gameW = 1920;
  let gameH = 1080;
  let hudScale = 0.6732;
  let windowMode = 2;
  const writeGameCfg = () => fs.writeFileSync(path.join(leagueDir, 'Config', 'game.cfg'), `[General]\nWindowMode=${windowMode}\n[HUD]\nGlobalScale=${hudScale}\n`);
  writeGameCfg();

  // Copy/hardlink exe so subsequent builds in the worktree aren't file-locked.
  const exeCopy = path.join(runDir, 'locket-use.exe');
  try {
    fs.linkSync(opts.exe, exeCopy);
  } catch {
    fs.copyFileSync(opts.exe, exeCopy);
  }
  // With its symbols beside it, a crash says where. Without them, as on GitHub, only how.
  try {
    fs.linkSync(opts.exe.replace(/\.exe$/, '.pdb'), path.join(runDir, 'locket.pdb'));
  } catch {}

  const children: ChildProcess[] = [];
  let appExited: { code: number | null; sig: string | null } | null = null;
  // After a crash Locket starts itself again, which is none of our children, and its tray may open a window meanwhile. Only what runs from this session's own copy is ended.
  const endReturned = () => {
    if (!appExited?.code) return;
    try {
      execFileSync('powershell', ['-NoProfile', '-Command', 'while ($p = Get-Process | Where-Object Path -eq $env:LOCKET_COPY) { $p | ForEach-Object { Stop-Process -Id $_.Id -Force }; Start-Sleep -Milliseconds 200 }'], { env: { ...process.env, LOCKET_COPY: exeCopy }, stdio: 'ignore', timeout: 10000 });
    } catch {}
  };
  const killChildren = () => {
    endReturned();
    for (const c of children) {
      try {
        c.kill();
      } catch {}
    }
  };

  // Start fake OP.GG (always, so chaos works and no live OP.GG calls are needed).
  const opggProc = spawn('node', [path.join(E2E, 'opgg.ts')], { cwd: runDir, stdio: ['ignore', 'pipe', 'pipe'] });
  children.push(opggProc);
  const opggPort = await waitFileNum(path.join(runDir, 'opgg-port.txt'));

  // Start fake League client in lcu or game modes.
  let lcuPort: number | null = null;
  if (opts.mode === 'lcu' || opts.mode === 'game') {
    ensureCert(runDir);
    const fakeProc = spawn('node', [path.join(E2E, 'fake.ts')], { cwd: runDir, stdio: ['ignore', 'pipe', 'pipe'] });
    children.push(fakeProc);
    lcuPort = await waitFileNum(path.join(runDir, 'port.txt'));
  }

  // Start stage.ps1 in game mode for overlay testing.
  let stage: StageHandle | null = null;
  if (opts.mode === 'game') {
    stage = await startStage(runDir);
    children.push(stage.p);
    await stage.call('open', gameW, gameH);
  }

  // Launch Locket with Rune's live inspect socket over stdin/stdout.
  const env = {
    ...process.env,
    LOCKET_TEST: '1',
    RUST_BACKTRACE: 'full',
    LOCALAPPDATA: dataDir,
    LOCKET_LEAGUE_DIR: leagueDir,
    LOCKET_OPGG_URL: `http://127.0.0.1:${opggPort}`,
    ...(lcuPort ? { LOCKET_GAME_URL: `https://127.0.0.1:${lcuPort}` } : {}),
    ...(opts.matchup ? { LOCKET_DEMO: opts.matchup } : {}),
    ...(opts.step ? { LOCKET_DEMO_STEP: opts.step } : {}),
  };
  const locketArgs = opts.mode === 'demo' ? ['--demo', '--inspect-socket', 'stdin', '--inspect-background'] : ['--open', '--inspect-socket', 'stdin', '--inspect-background'];

  let appProc!: ChildProcess;
  let stderrLines: string[] = [];
  let stderrCursor = 0;
  let logOffset = 0;
  const logFile = path.join(locketHome, 'log.txt');

  const pending = new Map<number, { resolve: (v: unknown) => void; reject: (e: Error) => void }>();
  let rpcId = 0;

  function spawnApp() {
    const p = spawn(exeCopy, locketArgs, { cwd: USE_DIR, env, stdio: ['pipe', 'pipe', 'pipe'] });
    children.push(p);
    const lines: string[] = [];
    let crashed = false;
    [appProc, appExited, stderrLines, stderrCursor, logOffset] = [p, null, lines, 0, 0];

    readline.createInterface({ input: p.stderr! }).on('line', (line) => {
      if (!line.trim()) return;
      // A crash goes into the log whole, with how it got there.
      crashed ||= /panicked/i.test(line);
      if (crashed) fs.appendFileSync(path.join(USE_DIR, 'daemon.log'), line + '\n');
      lines.push(line);
      if (lines.length > 500) {
        lines.shift();
        stderrCursor = Math.max(0, stderrCursor - 1);
      }
    });

    readline.createInterface({ input: p.stdout! }).on('line', (line) => {
      let msg: { id: number; error?: { message?: string }; result?: unknown };
      try {
        msg = JSON.parse(line);
      } catch {
        return;
      }
      const cb = pending.get(msg.id);
      if (!cb) return;
      pending.delete(msg.id);
      if (msg.error) cb.reject(new Error(msg.error.message || JSON.stringify(msg.error)));
      else cb.resolve(msg.result);
    });

    // Written to after it ended, its stdin says so here; who asked hears it from the exit.
    p.stdin!.on('error', () => {});
    p.on('exit', (code, sig) => {
      children.splice(children.indexOf(p), 1);
      appExited = { code, sig };
      for (const [, cb] of pending) cb.reject(new Error(`locket exited (${code ?? sig})`));
      pending.clear();
    });
  }

  function rpc(method: string, params: Record<string, unknown> = {}, timeoutMs = 15000): Promise<unknown> {
    if (appExited) return Promise.reject(new Error(`locket already exited (${appExited.code ?? appExited.sig})`));
    return new Promise((resolve, reject) => {
      const id = ++rpcId;
      const timer = setTimeout(() => {
        if (pending.delete(id)) reject(new Error(`rpc ${method} timed out after ${timeoutMs}ms`));
      }, timeoutMs);
      pending.set(id, {
        resolve: (v) => {
          clearTimeout(timer);
          resolve(v);
        },
        reject: (e) => {
          clearTimeout(timer);
          reject(e);
        },
      });
      appProc.stdin!.write(JSON.stringify({ jsonrpc: '2.0', id, method, params }) + '\n');
    });
  }

  function drainDiagnostics(ram = true) {
    const newStderr = stderrLines.slice(stderrCursor);
    stderrCursor = stderrLines.length;
    let newLogs: string[] = [];
    try {
      const st = fs.statSync(logFile);
      if (st.size > logOffset) {
        const fd = fs.openSync(logFile, 'r');
        const buf = Buffer.alloc(st.size - logOffset);
        fs.readSync(fd, buf, 0, buf.length, logOffset);
        fs.closeSync(fd);
        logOffset = st.size;
        newLogs = buf.toString('utf8').split(/\r?\n/).filter(Boolean);
      }
    } catch {}
    // What went wrong is on the lines after the one that says where.
    const perfWarnings = newStderr.flatMap((l, i) => (/panicked/i.test(l) ? [newStderr.slice(i, i + 4).join(' ')] : l.startsWith('rune:') ? [l] : []));
    return { stderr: newStderr, perfWarnings, log: newLogs, ramMb: ram ? readRamMb(appProc.pid) : null };
  }

  let hello: { protocol?: string } = {};
  let windowSize = parseSize(opts.size);
  let lastRevision = 0;

  /** Starts Locket, with a handshake and a wait for its first presented frame. */
  async function startApp() {
    spawnApp();
    try {
      hello = (await rpc('hello')) as { protocol?: string };
    } catch (e) {
      // That's how a second one ends.
      throw appExited?.code === 0 ? new Error('another Locket for tests is open, maybe from another worktree') : e;
    }
    const [width, height] = parseSize(opts.size);
    windowSize = [width, height];
    try {
      await rpc('wait', { frame: 1, timeout: 10 });
    } catch {}
    try {
      const resized = (await rpc('window.resize', { width, height, awaitFrame: true })) as { width?: number; height?: number };
      if (typeof resized?.width === 'number' && typeof resized?.height === 'number' && resized.width > 0 && resized.height > 0) {
        windowSize = [resized.width, resized.height];
      }
    } catch {}
    await new Promise((r) => setTimeout(r, 400));
    lastRevision = 0;
    try {
      const initDiff = (await rpc('tree.diff', {})) as { revision?: number };
      lastRevision = initDiff?.revision || 0;
    } catch {}
  }

  /** Quits Locket as the player does, and waits until it's gone. */
  async function stopApp() {
    if (!appExited) {
      const p = appProc;
      const gone = new Promise((r) => p.once('exit', r));
      rpc('quit', { confirm: true }, 2000).catch(() => {});
      const late = setTimeout(() => p.kill(), 3000);
      await gone;
      clearTimeout(late);
    }
    endReturned();
  }

  /** Until Locket listens to the fake client and knows who the player is. */
  async function connected() {
    const end = Date.now() + 15000;
    while (Date.now() < end) {
      const s = (await httpGetJson(lcuPort!, '/_do/state', true)).body as FakeState;
      if (s.clients > 0 && s.log.includes('GET /lol-summoner/v1/current-summoner')) return;
      await new Promise((r) => setTimeout(r, 50));
    }
    throw new Error('Locket did not connect to the fake League client');
  }

  await startApp();

  async function resolveTarget(target: string): Promise<TreeElement> {
    if (!target) throw new Error('missing target');
    for (const field of ['key', 'label', 'text'] as const) {
      const res = (await rpc('find', { [field]: target, limit: 10 })) as { match?: TreeElement; candidates?: TreeElement[] };
      if (res.match) return res.match;
      if (res.candidates && res.candidates.length > 0) {
        const exact = res.candidates.find((c) => c[field] === target);
        return exact || res.candidates[0]!;
      }
    }
    throw new Error(`control not found: "${target}"`);
  }

  async function waitIdle(timeout = 3.0) {
    try {
      await rpc('wait', { idle: true, timeout });
    } catch {}
    await new Promise((r) => setTimeout(r, 120));
  }

  async function getTree(): Promise<TreePayload> {
    const raw = (await rpc('tree')) as { tree?: TreePayload } | TreePayload;
    return (raw as { tree?: TreePayload }).tree || (raw as TreePayload);
  }

  async function sendInput(events: Record<string, unknown>[], timeout = 1.5) {
    try {
      await rpc('input', { events, awaitFrame: true, timeout });
    } catch (e) {
      // Only ignore Rune's expected awaitFrame wait timeout (e.g. a valid key causing no
      // immediate redraw); never swallow outer RPC timeouts ("rpc input timed out after ...ms").
      if (!/^timed out after [\d.]+s waiting on window\b/i.test((e as Error).message || '')) throw e;
    }
  }

  async function inspect(optsIn: { a11y?: boolean; snap?: string } = {}) {
    const tree = await getTree();
    let a11y = null;
    if (optsIn.a11y !== false) {
      try {
        a11y = await rpc('a11y.audit', { contrast: true, minTargetSize: 24 });
      } catch {}
    }
    let snapPath: string | null = null;
    if (optsIn.snap) {
      snapPath = prepareOutputPath(USE_DIR, String(optsIn.snap), '.png');
      await rpc('snap', { path: snapPath });
    }
    const audit = auditTree(tree, a11y as Parameters<typeof auditTree>[1]);
    const diag = drainDiagnostics();
    return { viewport: tree.viewport, animating: tree.animating, tooltip: tree.tooltip || null, pointer: tree.pointer || null, snap: snapPath, controls: summarizeControls(tree), audit, ...diag };
  }

  const startedAt = Date.now();
  let shuttingDown = false;
  const cleanup = () => {
    killChildren();
    try {
      fs.rmSync(opts.session, { force: true });
    } catch {}
    process.exit(0);
  };
  async function shutDown() {
    if (shuttingDown) return;
    shuttingDown = true;
    try {
      await rpc('quit', { confirm: true }, 2000);
    } catch {}
    setTimeout(cleanup, 250);
  }
  // The player's own game comes first: with one on, nothing here keeps running.
  const watch = setInterval(() => askForGame((on) => {
    if (!on || shuttingDown) return;
    fs.appendFileSync(path.join(USE_DIR, 'daemon.log'), 'a League game started, so this session ended\n');
    void shutDown();
  }), 5000);
  watch.unref();

  const server = http.createServer((req, res) => {
    let raw = '';
    req.on('data', (d) => (raw += d));
    req.on('end', async () => {
      const send = (obj: unknown, code = 200) => {
        res.writeHead(code, { 'content-type': 'application/json' });
        res.end(JSON.stringify(obj));
      };
      let body: Record<string, unknown> = {};
      try {
        body = raw ? JSON.parse(raw) : {};
      } catch {
        return send({ error: 'invalid json' }, 400);
      }

      try {
        if (req.url === '/status') {
          return send({
            ok: true,
            pid: appProc.pid,
            daemonPid: process.pid,
            mode: opts.mode,
            size: opts.size,
            ramMb: readRamMb(appProc.pid),
            uptimeMs: Date.now() - startedAt,
            lcuPort,
            opggPort,
            stderrCount: stderrLines.length,
            icons: fs.existsSync(path.join(locketHome, 'icons')) ? fs.readdirSync(path.join(locketHome, 'icons')).length : 0,
            exited: appExited,
            protocol: hello?.protocol || 'rune-inspect',
          });
        }

        if (req.url === '/look') return send(await inspect(body as { a11y?: boolean; snap?: string }));

        if (req.url === '/click') {
          let x = body.x as number | undefined;
          let y = body.y as number | undefined;
          let matched: TreeElement | null = null;
          if (x == null || y == null) {
            matched = await resolveTarget(body.target as string);
          }
          if (!body.allowDestructive && matched && ['really'].includes(matched.key || '')) {
            return send({ error: `blocked destructive button "${matched.key}" (pass --allow-destructive to override)` }, 403);
          }
          const beforeDiff = (await rpc('tree.diff', { sinceRevision: lastRevision })) as { revision?: number };
          const beforeRev = beforeDiff?.revision ?? lastRevision;
          const zoom = x != null && y != null ? viewToWindowScale(await getTree(), windowSize) : 1;
          const ev = buildPointerEvent('click', { matched, x, y, right: !!body.right }, zoom);
          await sendInput([ev]);
          await waitIdle((body.timeout as number) || 3.0);
          const diff = (await rpc('tree.diff', { sinceRevision: beforeRev })) as { revision?: number };
          lastRevision = diff?.revision ?? lastRevision;
          const diffSummary = summarizeDiff(diff);
          const state = await inspect({ snap: body.snap as string | undefined, a11y: (body.a11y as boolean) ?? false });
          const deadClick = !diffSummary.changed && !state.tooltip;
          if (deadClick) {
            state.audit.warnings.push({ kind: 'dead-click', detail: `clicking ${matched ? matched.key || matched.label : `${Math.round(x!)}/${Math.round(y!)}`} caused no semantic tree change` });
          }
          return send({ clicked: matched ? { key: matched.key, label: matched.label, rect: matched.rect } : { x, y }, diff: diffSummary, deadClick, ...state });
        }

        if (req.url === '/hover') {
          const x = body.x as number | undefined;
          const y = body.y as number | undefined;
          let matched: TreeElement | null = null;
          if (x == null || y == null) {
            matched = await resolveTarget(body.target as string);
          }
          const zoom = x != null && y != null ? viewToWindowScale(await getTree(), windowSize) : 1;
          const ev = buildPointerEvent('move', { matched, x, y }, zoom);
          await sendInput([ev]);
          await new Promise((r) => setTimeout(r, 350));
          const state = await inspect({ snap: body.snap as string | undefined, a11y: false });
          return send({ hovered: matched ? { key: matched.key, label: matched.label } : { x, y }, ...state });
        }

        if (req.url === '/type') {
          const text = String(body.text || '');
          const beforeRev = lastRevision;
          await sendInput([{ t: 0, type: 'type', text }]);
          await waitIdle(2.5);
          const diff = (await rpc('tree.diff', { sinceRevision: beforeRev })) as { revision?: number };
          lastRevision = diff?.revision ?? lastRevision;
          const state = await inspect({ snap: body.snap as string | undefined, a11y: false });
          return send({ typed: text, diff: summarizeDiff(diff), ...state });
        }

        if (req.url === '/key') {
          const name = normalizeKeyName(String(body.name || ''));
          const beforeRev = lastRevision;
          await sendInput([{ t: 0, type: 'key', name, ...((body.mods as object) || {}) }]);
          await waitIdle(2.5);
          const diff = (await rpc('tree.diff', { sinceRevision: beforeRev })) as { revision?: number };
          lastRevision = diff?.revision ?? lastRevision;
          const state = await inspect({ snap: body.snap as string | undefined, a11y: false });
          return send({ key: name, diff: summarizeDiff(diff), ...state });
        }

        if (req.url === '/back') {
          const beforeRev = lastRevision;
          await sendInput([{ t: 0, type: 'key', name: 'BrowserBack' }]);
          await waitIdle(2.5);
          const diff = (await rpc('tree.diff', { sinceRevision: beforeRev })) as { revision?: number };
          lastRevision = diff?.revision ?? lastRevision;
          const state = await inspect({ snap: body.snap as string | undefined, a11y: false });
          return send({ key: 'BrowserBack', diff: summarizeDiff(diff), ...state });
        }

        if (req.url === '/scroll') {
          const dy = Number(body.dy ?? -300);
          const tree0 = await getTree();
          const [vw, vh] = tree0.viewport || [960, 1000];
          const zoom = viewToWindowScale(tree0, windowSize);
          const x = ((body.x as number) ?? vw! / 2) * zoom;
          const y = ((body.y as number) ?? vh! / 2) * zoom;
          await sendInput([{ t: 0, type: 'wheel', x, y, dx: 0, dy }]);
          await waitIdle(2.0);
          const state = await inspect({ snap: body.snap as string | undefined, a11y: false });
          return send({ scrolled: dy, ...state });
        }

        if (req.url === '/resize') {
          const width = Number(body.width);
          const height = Number(body.height);
          // To the size it has already, no frame is drawn and waiting for one takes ten seconds.
          if (width !== windowSize[0] || height !== windowSize[1]) {
            const resized = (await rpc('window.resize', { width, height, awaitFrame: true })) as { width?: number; height?: number };
            if (typeof resized?.width === 'number' && typeof resized?.height === 'number' && resized.width > 0 && resized.height > 0) {
              windowSize = [resized.width, resized.height];
            } else {
              windowSize = [width, height];
            }
          }
          await waitIdle(2.5);
          const state = await inspect({ snap: body.snap as string | undefined, a11y: true });
          return send({ resized: windowSize, ...state });
        }

        if (req.url === '/appearance') {
          const patch: Record<string, unknown> = {};
          if (body.scheme) patch.scheme = body.scheme;
          if (typeof body.reduceMotion === 'boolean') patch.reduceMotion = body.reduceMotion;
          if (typeof body.reduceTransparency === 'boolean') patch.reduceTransparency = body.reduceTransparency;
          if (typeof body.increaseContrast === 'boolean') patch.increaseContrast = body.increaseContrast;
          if (body.textScale != null) patch.textScale = Number(body.textScale);
          await rpc('window.appearance', { ...patch, awaitFrame: true });
          await waitIdle(2.0);
          const state = await inspect({ snap: body.snap as string | undefined, a11y: true });
          return send({ appearance: patch, ...state });
        }

        if (req.url === '/save-repro') {
          const out = prepareOutputPath(USE_DIR, String(body.name || `repro-${Date.now()}`), '.runecap');
          const result = await rpc('capture.save', { path: out });
          return send({ path: out, ...(result as object) });
        }

        if (req.url === '/lcu') {
          if (!lcuPort) return send({ error: 'session not started in --mode lcu or --mode game' }, 400);
          const step = String(body.step || 'state');
          const out = await httpGetJson(lcuPort, `/_do/${step}`, true);
          if (out.status !== 200) return send({ error: `the fake client knows no step "${step}"` }, 400);
          await new Promise((r) => setTimeout(r, Number(body.waitMs ?? 350)));
          return send({ step, lcu: out.body, ...drainDiagnostics(body.waitMs == null) });
        }

        // What's on the screen, without the audit: for asking five times a second.
        if (req.url === '/tree') {
          const tree = appExited ? null : await getTree();
          return send({ tree, exited: appExited, ...drainDiagnostics(false) });
        }

        // Another player's evening: Locket anew with these builds saved, and League and OP.GG as they start.
        if (req.url === '/restart') {
          if (!lcuPort) return send({ error: 'session not started in --mode lcu or --mode game' }, 400);
          let saved: SavedMode;
          try {
            saved = validateSavedMode(body.saved ?? 'none');
          } catch (e) {
            return send({ error: (e as Error).message }, 400);
          }
          if (body.size) opts.size = String(body.size);
          await stopApp();
          await httpGetJson(opggPort, '/_chaos?off');
          await httpGetJson(lcuPort, '/_do/reset', true);
          const builds = seedSavedBuilds(locketHome, saved, path.join(ROOT, 'tests', 'opgg', 'e2e.json'));
          writeSettings();
          await startApp();
          await connected();
          writeSession();
          return send({ ok: true, pid: appProc.pid, saved, builds, size: opts.size });
        }

        if (req.url === '/opgg-asked') return send((await httpGetJson(opggPort, '/_asked')).body);

        if (req.url === '/chaos') {
          const query = String(body.query || '');
          const out = await httpGetJson(opggPort, `/_chaos?${query}`, false);
          return send({ chaos: out.body });
        }

        if (req.url === '/overlay') {
          if (!stage) return send({ error: 'overlay requires --mode game' }, 400);
          const cmd = String(body.cmd || '');
          const a = Array.isArray(body.args) ? (body.args as string[]) : [];
          if (cmd === 'scale') {
            hudScale = Number(a[0]);
            writeGameCfg();
            return send({ hudScale, windowMode });
          }
          if (cmd === 'window-mode') {
            windowMode = Number(a[0]);
            writeGameCfg();
            return send({ hudScale, windowMode });
          }
          if (cmd === 'open') {
            gameW = Number(a[0]) || 1920;
            gameH = Number(a[1]) || 1080;
            return send({ ok: await stage.call('open', gameW, gameH), size: [gameW, gameH] });
          }
          if (cmd === 'tab') {
            const on = a[0] !== 'off' && a[0] !== 'false' && a[0] !== '0';
            return send({ ok: await stage.call('title', on ? 'Tab' : ''), tab: on });
          }
          if (cmd === 'front' || cmd === 'order') return send({ result: await stage.call(cmd) });
          if (cmd === 'shot') {
            const name = String(a[0] || `overlay-${Date.now()}`).replace(/[^a-zA-Z0-9._-]/g, '_');
            const bgName = a[1] || '';
            const bgFile = bgName && seed && fs.existsSync(path.join(seed, `${bgName}.png`)) ? path.join(seed, `${bgName}.png`) : null;
            const out = path.join(USE_DIR, name.endsWith('.png') ? name : `${name}.png`);
            const windows = (await stage.call('shot', out, ...(bgFile ? [bgFile] : []))) as StageWindow[];
            const marks = windows.filter((w) => w.what === 'locket-panel' && w.lit > 20);
            const outOfBounds = marks.filter((w) => w.x < 0 || w.y < 0 || w.x + w.w > gameW || w.y + w.h > gameH);
            return send({ path: out, game: [gameW, gameH], marks, outOfBounds, windows, ...drainDiagnostics() });
          }
          return send({ error: `unknown overlay command: ${cmd}` }, 400);
        }

        if (req.url === '/stop') {
          send({ ok: true });
          return void shutDown();
        }

        return send({ error: `unknown endpoint: ${req.url}` }, 404);
      } catch (e) {
        return send({ error: (e as Error).message || String(e), ...drainDiagnostics() }, 500);
      }
    });
  });

  await new Promise<void>((resolve) => server.listen(0, '127.0.0.1', resolve));
  const port = (server.address() as import('node:net').AddressInfo).port;
  function writeSession() {
    fs.writeFileSync(
      opts.session,
      JSON.stringify({ port, daemonPid: process.pid, appPid: appProc.pid, mode: opts.mode, size: opts.size, lcuPort, opggPort, startedAt }, null, 2),
    );
  }
  writeSession();
  process.on('SIGINT', cleanup);
  process.on('SIGTERM', cleanup);
}

const isMain = process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isMain) {
  main().catch((e) => {
    const msg = `daemon fatal: ${(e as Error).stack || (e as Error).message || e}\n`;
    try {
      fs.appendFileSync(path.join(USE_DIR, 'daemon.log'), msg);
    } catch {}
    console.error(msg);
    process.exit(1);
  });
}
