// What run.ts and game.ts share: a throwaway League folder, the fake client and a Locket of our own.
// It runs as locket-test.exe with LOCKET_TEST set, so the player's Locket can stay open beside it.
import path from 'node:path';
import fs from 'node:fs';
import https from 'node:https';
import readline from 'node:readline';
import { spawn, execSync, execFileSync, type ChildProcess } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { resolveSeedDir } from './league.ts';
import type { FakeState, StageWindow } from './types.ts';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const from = path.resolve(process.argv[2]!);
// Where its Lockets write how long each part takes (trace.ts reads it), from where the command was given.
if (process.env.LOCKET_OTEL_FILE) process.env.LOCKET_OTEL_FILE = path.resolve(process.env.LOCKET_OTEL_FILE);
process.chdir(HERE);

export interface Kit {
  bad: number;
  home: string;
  seed: string;
  env: Record<string, string>;
  exe: string;
  sleep: (ms: number) => Promise<void>;
  step: (s: string) => Promise<FakeState>;
  ps: () => Promise<{ id: number; mode: string }[]>;
  stop: () => Promise<void>;
  untilPs: (f: (p: { id: number; mode: string }[]) => boolean, ms?: number) => Promise<{ id: number; mode: string }[]>;
  check: (n: string, ok: unknown, x?: unknown) => void;
  until: (f: (s: FakeState) => unknown, ms?: number) => Promise<FakeState>;
  start: (args?: string[], more?: Record<string, string>) => ChildProcess;
  run: (f: () => Promise<void>) => Promise<void>;
  opgg: () => Promise<{ asked: string[]; unknown: string[]; all?: number }>;
  opggUrl: () => string;
  fetched: () => number;
  helper: <T>(file: string, read: (l: string) => T) => Promise<{ p: ChildProcess; next: () => Promise<T> }>;
  clock: () => Promise<(id: number) => Promise<number>>;
  stage: () => Promise<(...c: (string | number)[]) => Promise<StageWindow[] | string>>;
}

export default function kit(data: string, keep: boolean): Kit {
  const home = process.cwd() + '/' + data;
  const env: Record<string, string> = { ...process.env, LOCKET_TEST: '1', LOCKET_LEAGUE_DIR: process.cwd() + '/League', LOCALAPPDATA: home } as Record<string, string>;
  if (!keep) fs.rmSync(data, { recursive: true, force: true });
  fs.mkdirSync(data + '/locket', { recursive: true });
  fs.rmSync('League', { recursive: true, force: true });
  fs.mkdirSync('League/Config', { recursive: true });

  // Saved names and icons, so the test needs no downloads. Not in git; without it the app fetches them, and a run that
  // passes keeps them for the next. FRESH=1 leaves the icons out: a pick right after installing. FRESH=new leaves only the
  // runes, faces, items and spells, which are fetched while nothing is going on: a champion that isn't one of yours.
  // A worktree has none, and uses the main checkout's.
  const seed = resolveSeedDir(HERE);
  if (fs.existsSync(seed) && (!keep || !fs.existsSync(data + '/locket/patch.txt')))
    fs.cpSync(seed, data, {
      recursive: true,
      filter: (f) => {
        const i = f.slice(seed.length).split(/[\\/]icons[\\/]?/)[1];
        return !process.env.FRESH || i === undefined || (process.env.FRESH === 'new' && (!i || /perk-images|img_champion_[^c]|img_item_|Summoner|^patch/.test(i)));
      },
    });

  // Icons are kept as large as the last windows drew them, so another SIZE has its own: its first run makes them, as after resizing the window.
  const drawn = data + '/locket/icons/ready.bin';
  const sized = seed + '/ready-' + process.env.SIZE + '.bin';
  const other = process.env.SIZE && !process.env.FRESH && !keep;
  if (other && fs.existsSync(sized)) fs.copyFileSync(sized, drawn);

  const saved = (dir: string) => {
    try {
      return fs.readdirSync(dir + '/locket/icons');
    } catch {
      return [];
    }
  };
  const had = saved(data).length;
  const save = () => {
    try {
      const v = fs.readFileSync(data + '/locket/patch.txt', 'utf8');
      fs.mkdirSync(seed + '/locket', { recursive: true });
      for (const x of ['icons', v, 'patch.txt'])
        fs.cpSync(data + '/locket/' + x, seed + '/locket/' + x, { recursive: true, filter: (f) => !process.env.SIZE || !f.endsWith('ready.bin') });
    } catch (e) {
      console.log('names and icons not kept:', (e as Error).message);
    }
  };

  // A link, so it takes no room; a copy where the disk can't.
  const exe = home + '/locket-test.exe';
  fs.rmSync(exe, { force: true });
  try {
    fs.linkSync(from, exe);
  } catch {
    fs.copyFileSync(from, exe);
  }

  // A throwaway certificate for 127.0.0.1, made on first use.
  if (!fs.existsSync('key.pem'))
    execSync('openssl req -x509 -newkey rsa:2048 -nodes -days 3650 -subj "/CN=127.0.0.1" -keyout key.pem -out cert.pem', {
      stdio: 'ignore',
      env: { ...process.env, MSYS_NO_PATHCONV: '1', PATH: process.env.PATH + ';C:\\Program Files\\Git\\usr\\bin;C:\\Program Files\\Git\\mingw64\\bin' },
    });

  // OP.GG is in a process of its own.
  for (const f of ['port.txt', 'opgg-port.txt']) fs.rmSync(f, { force: true });
  const opgg = spawn('node', ['opgg.ts'], { stdio: 'inherit' });
  const opggUrl = () => 'http://127.0.0.1:' + fs.readFileSync('opgg-port.txt', 'utf8').trim();

  // Without a seed, as on GitHub: Riot's names first, else the app downloads them in the middle of the first checks.
  const names = async () => {
    const cdn = 'https://ddragon.leagueoflegends.com';
    const get = async (p: string) => (await fetch(cdn + p, { signal: AbortSignal.timeout(20000) })).text();
    const v = JSON.parse(await get('/api/versions.json'))[0];
    const dir = data + '/locket/';
    fs.mkdirSync(dir + v, { recursive: true });
    await Promise.all(
      ['champion.json', 'summoner.json', 'runesReforged.json'].map(async (f) => {
        const b = await get(`/cdn/${v}/data/en_US/${f}`);
        JSON.parse(b);
        fs.writeFileSync(dir + v + '/' + f, b);
      }),
    );
    fs.writeFileSync(dir + 'patch.txt', v);
  };

  const fake = spawn('node', ['fake.ts'], { stdio: 'inherit' });
  const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));

  const step = (s: string) =>
    new Promise<FakeState>((ok, no) =>
      https
        .get({ host: '127.0.0.1', port: +fs.readFileSync('port.txt', 'utf8'), path: '/_do/' + s, rejectUnauthorized: false, agent: false }, (r) => {
          let b = '';
          r.on('data', (d) => (b += d)).on('end', () => ok(JSON.parse(b)));
        })
        .on('error', no),
    );

  // Our Lockets, from one helper that stays: a new PowerShell for every look took a second.
  let eyes: { p: ChildProcess; next: () => Promise<{ id: number; mode: string }[]> } | undefined;
  const ps = async () => {
    const { p, next } = await (eyes ??= await t.helper('ps.ps1', JSON.parse));
    p.stdin!.write('\n');
    return next();
  };
  const stop = async () => {
    for (const x of await ps()) {
      try {
        process.kill(x.id);
      } catch {}
    }
  };
  const untilPs = async (f: (p: { id: number; mode: string }[]) => boolean, ms = 5000) => {
    const from = Date.now();
    let p = await ps();
    while (!f(p) && Date.now() - from < ms) {
      await sleep(100);
      p = await ps();
    }
    return p;
  };

  const t: Kit = {
    bad: 0,
    home: home + '/locket',
    seed,
    env,
    exe,
    sleep,
    step,
    ps,
    stop,
    untilPs,
    check(n, ok, x) {
      const pass = !!ok;
      console.log(pass ? 'PASS' : 'FAIL', n, pass ? '' : JSON.stringify(x));
      if (!pass) t.bad++;
    },
    async until(f, ms = 15000) {
      const from = Date.now();
      let s: FakeState;
      while (Date.now() - from < ms) {
        s = await step('state');
        if (f(s)) return s;
        await sleep(200);
      }
      return s!;
    },
    start: (args = ['--tray'], more = {}) => { const p = spawn(exe, args, { env: { ...env, ...more }, detached: true, stdio: 'ignore' }); p.unref(); return p; },
    async run(f) {
      try {
        const up = (f: string) => {
          try {
            return +fs.readFileSync(f, 'utf8') > 0;
          } catch {
            return false;
          }
        };
        for (let i = 0; i < 200 && !(up('port.txt') && up('opgg-port.txt')); i++) await sleep(100);
        env.LOCKET_GAME_URL = 'https://127.0.0.1:' + fs.readFileSync('port.txt', 'utf8').trim();
        env.LOCKET_OPGG_URL = opggUrl();
        if (!fs.existsSync(data + '/locket/patch.txt')) await names();
        await f();
        const { unknown } = await t.opgg();
        t.check('OP.GG is asked the way the saved answers were (else run it once with RECORD=1)', !unknown.length, unknown);
      } catch (e) {
        console.error('FAIL', e);
        t.bad++;
      }
      await stop();
      fake.kill();
      opgg.kill();
      if (other && fs.existsSync(drawn)) fs.copyFileSync(drawn, sized);
      if (!t.bad && !keep) save();
      console.log(t.bad ? t.bad + ' FAILED' : 'ALL PASS');
      process.exit(t.bad ? 1 : 0);
    },
    /// What OP.GG was asked so far, and what it was never asked before in that way.
    opgg: async () => (await fetch(opggUrl() + '/_asked')).json() as Promise<{ asked: string[]; unknown: string[]; all?: number }>,
    opggUrl,
    /// How many pictures the app had to download so far.
    fetched: () => saved(data).length - had,
    /// A PowerShell script that answers a line with a line.
    async helper(file, read) {
      const p = spawn('powershell', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', file], { stdio: ['pipe', 'pipe', 'inherit'] });
      const waiting: ((v: unknown) => void)[] = [];
      const said: unknown[] = [];
      readline.createInterface({ input: p.stdout! }).on('line', (l) => {
        let v: unknown;
        try {
          v = read(l);
        } catch {
          return;
        }
        waiting.length ? waiting.shift()!(v) : said.push(v);
      });
      const next = () => (said.length ? Promise.resolve(said.shift()) : new Promise((r) => waiting.push(r))) as Promise<unknown>;
      await next();
      return { p, next: next as () => Promise<never> };
    },
    /// Seconds of processor time a process has used: see clock.ps1.
    async clock() {
      const { p, next } = await t.helper('clock.ps1', (l) => l);
      return (id: number) => {
        p.stdin!.write(id + '\n');
        return next().then(Number) as Promise<number>;
      };
    },
    /// The stand-in game and the eyes on the hidden desktop: see stage.ps1.
    async stage() {
      const { p, next } = await t.helper('stage.ps1', JSON.parse);
      return async (...c: (string | number)[]) => {
        p.stdin!.write(c.join('|') + '\n');
        const v = (await next()) as StageWindow[] & { error?: string };
        if (v && v.error) throw Error(c[0] + ': ' + v.error);
        return v;
      };
    },
  };
  return t;
}
