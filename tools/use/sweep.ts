// Fast headless audit across Locket's named scenes, window sizes, themes, and motion scripts.
// Run via `./x.cmd use sweep [--filter <pat>] [--sizes 640x720,960x1000,1920x1040] [--themes 0] [--reduced-motion] [--text-scale 1.0] [--motion] [--snap-failures]`
import fs from 'node:fs';
import path from 'node:path';
import { spawn, execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { auditTree, filterMotionFindings } from './check.ts';
import type { AuditResult, MotionAllowEntry, TreePayload } from '../e2e/types.ts';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(HERE, '../..');
const OUT = path.join(ROOT, 'target', 'x', 'sweep');

interface SweepOptions {
  exe: string;
  filter: string;
  sizes: string[];
  themes: number[];
  reducedMotion: boolean;
  textScale: string | null;
  motion: boolean;
  snapFailures: boolean;
  concurrency: number;
  json: boolean;
}

function parseArgs(argv: string[]): SweepOptions {
  const opts: SweepOptions = {
    exe: path.join(ROOT, 'target', 'debug', 'locket.exe'),
    filter: '',
    sizes: ['640x720', '960x1000', '1920x1040'],
    themes: [0],
    reducedMotion: false,
    textScale: null,
    motion: false,
    snapFailures: true,
    concurrency: 3,
    json: false,
  };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i]!;
    if (a === '--exe') opts.exe = path.resolve(argv[++i]!);
    else if (a === '--filter') opts.filter = argv[++i] || '';
    else if (a === '--sizes') opts.sizes = (argv[++i] || '').split(',').filter(Boolean);
    else if (a === '--themes') opts.themes = (argv[++i] || '0').split(',').map(Number).filter((n) => !Number.isNaN(n));
    else if (a === '--all-themes') opts.themes = [0, 1, 2, 3, 4, 5];
    else if (a === '--reduced-motion') opts.reducedMotion = true;
    else if (a === '--text-scale') opts.textScale = argv[++i]!;
    else if (a === '--motion') opts.motion = true;
    else if (a === '--no-snap') opts.snapFailures = false;
    else if (a === '--jobs') opts.concurrency = Math.max(1, Math.min(6, Number(argv[++i]) || 2));
    else if (a === '--json') opts.json = true;
  }
  return opts;
}

function findSeedData(): string | null {
  const candidates = [
    path.join(ROOT, 'tools', 'e2e', 'seed'),
    (() => {
      try {
        const common = execFileSync('git', ['rev-parse', '--git-common-dir'], { cwd: ROOT }).toString().trim();
        return path.join(path.dirname(path.resolve(ROOT, common)), 'tools', 'e2e', 'seed');
      } catch {
        return '';
      }
    })(),
  ];
  return candidates.find((d) => d && fs.existsSync(path.join(d, 'locket', 'patch.txt'))) || null;
}

function runExe(exe: string, args: string[], env: NodeJS.ProcessEnv, timeoutMs = 45000): Promise<{ code: number; out: string; err: string }> {
  return new Promise((resolve) => {
    const p = spawn(exe, args, { env, stdio: ['ignore', 'pipe', 'pipe'] });
    let out = '';
    let err = '';
    let killed = false;
    const timer = setTimeout(() => {
      killed = true;
      p.kill();
    }, timeoutMs);
    p.stdout!.on('data', (d) => (out += d));
    p.stderr!.on('data', (d) => (err += d));
    p.on('close', (code) => {
      clearTimeout(timer);
      resolve({ code: killed ? 124 : code ?? 1, out, err });
    });
  });
}

function listScenes(exe: string, env: NodeJS.ProcessEnv): string[] {
  const raw = execFileSync(exe, ['--list-scenes'], { env, encoding: 'utf8' });
  return raw.split(/\r?\n/).map((s) => s.trim()).filter((s) => s && /^[a-z0-9-]+$/.test(s));
}

async function runPool<T, R>(items: T[], concurrency: number, fn: (item: T, idx: number) => Promise<R>): Promise<R[]> {
  const results = new Array<R>(items.length);
  let next = 0;
  await Promise.all(
    Array.from({ length: Math.min(concurrency, items.length) }, async () => {
      while (true) {
        const i = next++;
        if (i >= items.length) return;
        results[i] = await fn(items[i]!, i);
      }
    }),
  );
  return results;
}

interface MotionRunResult {
  name: string;
  code: number;
  strip: string;
  unexpected: ReturnType<typeof filterMotionFindings>['unexpected'];
  allowed: ReturnType<typeof filterMotionFindings>['allowed'];
  stderr: string;
}

async function runMotionChecks(exe: string, baseEnv: NodeJS.ProcessEnv): Promise<MotionRunResult[]> {
  const allow = JSON.parse(fs.readFileSync(path.join(HERE, 'motion-allow.json'), 'utf8')) as MotionAllowEntry[];
  const dir = path.join(OUT, 'motion');
  fs.mkdirSync(dir, { recursive: true });
  const settingsScript = path.join(dir, 'settings.json');
  fs.writeFileSync(settingsScript, JSON.stringify([{ t: 0.2, type: 'click', key: 'settings' }, { t: 1.0, type: 'key', name: 'Escape' }]));
  const drawerScript = path.join(dir, 'drawer.json');
  fs.writeFileSync(drawerScript, JSON.stringify([{ t: 0.2, type: 'click', key: 'more' }]));

  const runs = [
    { name: 'locking-play', scene: 'locking-play', frames: 72, every: 6, cols: 6, extra: [] as string[] },
    { name: 'arriving-play', scene: 'arriving-play', frames: 60, every: 6, cols: 5, extra: [] as string[] },
    { name: 'settings-open-close', scene: 'ready', frames: 110, every: 8, cols: 6, extra: ['--script', settingsScript] },
    { name: 'pick-drawer', scene: 'pick', frames: 48, every: 6, cols: 4, extra: ['--script', drawerScript] },
  ];

  const results: MotionRunResult[] = [];
  for (const r of runs) {
    const gate = path.join(dir, `${r.name}.gate.txt`);
    const strip = path.join(dir, `${r.name}.png`);
    fs.rmSync(gate, { force: true });
    const env = { ...baseEnv, RUNE_MOTION_GATE: gate, MOTION_GATE_REC: '0' };
    const args = ['--scene', r.scene, '--size', '960x1000', '--fps', '60', '--frames', String(r.frames), '--every', String(r.every), '--cols', String(r.cols), '--strip', strip, ...r.extra];
    const res = await runExe(exe, args, env, 60000);
    const text = fs.existsSync(gate) ? fs.readFileSync(gate, 'utf8') : '';
    const filtered = filterMotionFindings(text, allow, r.scene);
    results.push({ name: r.name, code: res.code, strip, ...filtered, stderr: res.err.trim() });
  }
  return results;
}

interface Failure {
  tag: string;
  scene: string;
  size: string;
  theme: number;
  snap?: string | null;
  errors: AuditResult['errors'];
  warnings: AuditResult['warnings'];
}

async function main() {
  const opts = parseArgs(process.argv.slice(2));
  if (!fs.existsSync(opts.exe)) {
    console.error(`sweep: exe not found at ${opts.exe}`);
    process.exit(2);
  }
  fs.mkdirSync(OUT, { recursive: true });
  const seed = findSeedData();
  const baseEnv: NodeJS.ProcessEnv = { ...process.env, LOCKET_TEST: '1', LOCKET_LEAGUE_DIR: path.join(OUT, 'noleague'), ...(seed ? { LOCALAPPDATA: seed } : {}) };

  const scenes = listScenes(opts.exe, baseEnv);
  // Skip live playback scenes in static settled sweep (they belong in --motion).
  const staticScenes = scenes.filter((s) => !s.endsWith('-play'));
  const selected = opts.filter ? staticScenes.filter((s) => s.includes(opts.filter)) : staticScenes;

  const jobs: { scene: string; size: string; theme: number }[] = [];
  for (const scene of selected) for (const size of opts.sizes) for (const theme of opts.themes) jobs.push({ scene, size, theme });

  const started = Date.now();
  const failures: Failure[] = [];
  const warningCases: Failure[] = [];
  let passed = 0;

  await runPool(jobs, opts.concurrency, async ({ scene, size, theme }, idx) => {
    const tag = `${scene}-${size}${theme ? `-t${theme}` : ''}`;
    const treePath = path.join(OUT, `tmp-${idx}.json`);
    const args = ['--scene', scene, '--size', size, '--settle', '--tree', treePath];
    if (opts.reducedMotion) args.push('--prefer', 'reduce-motion');
    if (opts.textScale) args.push('--text-scale', String(opts.textScale));
    const env = { ...baseEnv, LOCKET_THEME: String(theme) };
    const r = await runExe(opts.exe, args, env);
    let tree: TreePayload | null = null;
    try {
      tree = JSON.parse(fs.readFileSync(treePath, 'utf8'));
    } catch {}
    fs.rmSync(treePath, { force: true });

    if (r.code !== 0 || !tree) {
      failures.push({ tag, scene, size, theme, errors: [{ kind: 'crash', detail: `exit ${r.code}: ${r.err.trim().slice(0, 200)}` }], warnings: [] });
      return;
    }

    const audit = auditTree(tree, null, { scene });
    if (audit.errors.length > 0) {
      let snap: string | null = null;
      if (opts.snapFailures) {
        snap = path.join(OUT, `${tag}.png`);
        await runExe(opts.exe, ['--scene', scene, '--size', size, '--settle', '--snap', snap], env);
      }
      failures.push({ tag, scene, size, theme, snap, ...audit });
    } else {
      passed++;
      if (audit.warnings.length > 0) warningCases.push({ tag, scene, size, theme, ...audit });
    }
  });

  const motionResults = opts.motion ? await runMotionChecks(opts.exe, baseEnv) : [];
  const secs = ((Date.now() - started) / 1000).toFixed(1);

  if (opts.json) {
    console.log(JSON.stringify({ secs: Number(secs), total: jobs.length, passed, failures, warningCases, motionResults }, null, 2));
  } else {
    console.log(`sweep: ${passed}/${jobs.length} clean in ${secs}s (${failures.length} failed, ${warningCases.length} with warnings)`);
    for (const f of failures) {
      console.log(`FAIL ${f.tag}${f.snap ? ` -> ${f.snap}` : ''}`);
      for (const e of f.errors) console.log(`  ERR  [${e.kind}] ${e.detail}`);
    }
    const warnByKind = new Map<string, number>();
    for (const w of warningCases) for (const item of w.warnings) warnByKind.set(item.kind, (warnByKind.get(item.kind) || 0) + 1);
    if (warnByKind.size) {
      console.log('warnings summary:', [...warnByKind.entries()].map(([k, n]) => `${k}=${n}`).join(', '));
      for (const w of warningCases.slice(0, 10)) console.log(`  WARN ${w.tag}: ${w.warnings.map((x) => `[${x.kind}] ${x.detail}`).join(' | ')}`);
      if (warningCases.length > 10) console.log(`  ... and ${warningCases.length - 10} more warning cases`);
    }
    for (const m of motionResults) {
      console.log(`MOTION ${m.name}: ${m.unexpected.length} unexpected, ${m.allowed.length} allowed -> ${m.strip}`);
      for (const u of m.unexpected) console.log(`  FIND [${u.kind}] @${u.frame} ${u.path} ${u.detail}`);
    }
  }

  const motionFails = motionResults.filter((m) => m.code !== 0 || m.unexpected.length > 0).length;
  process.exit(failures.length > 0 || motionFails > 0 ? 1 : 0);
}

main().catch((e) => {
  console.error(e);
  process.exit(2);
});
