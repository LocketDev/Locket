// Helpers every e2e tool shares: where League is installed, how to read its lockfile and
// Config, and how to ask the LCU or LiveClientData a question. Consolidated from the copies
// that used to live in drift.js, kit.js, record-game.js, calibrate-hud.js and daemon.js.
import fs from 'node:fs';
import path from 'node:path';
import https from 'node:https';
import { execFileSync } from 'node:child_process';
import type { GameConfig, HttpAnswer, LcuTarget, Lockfile } from './types.ts';

// Same lookup everywhere: the env override, then Riot's own metadata, then the default path.
export function leagueDir(): string {
  if (process.env.LOCKET_LEAGUE_DIR) return process.env.LOCKET_LEAGUE_DIR;
  try {
    const t = fs.readFileSync(
      process.env.ProgramData + '/Riot Games/Metadata/league_of_legends.live/league_of_legends.live.product_settings.yaml',
      'utf8',
    );
    return /product_install_full_path:\s*"?([^"\r\n]+)/.exec(t)![1]!.trim();
  } catch {
    return 'C:/Riot Games/League of Legends';
  }
}

// The lockfile is `LeagueClient:<pid>:<port>:<password>:<protocol>`; the LCU expects riot:<password> basic auth.
export function readLockfile(dir: string): Lockfile | null {
  try {
    const [name, pid, port, password, protocol] = fs.readFileSync(path.join(dir, 'lockfile'), 'utf8').trim().split(':');
    if (name !== 'LeagueClient' || !port || !password) return null;
    return {
      pid: +pid!,
      port: +port,
      password: password!,
      protocol: protocol ?? 'https',
      auth: 'Basic ' + Buffer.from('riot:' + password).toString('base64'),
    };
  } catch {
    return null;
  }
}

// The seed directory: tools/e2e/seed here, or the main checkout's when this is a worktree.
export function resolveSeedDir(here: string): string {
  const local = path.join(here, 'seed');
  if (fs.existsSync(local)) return local;
  try {
    const common = execFileSync('git', ['rev-parse', '--git-common-dir'], { cwd: here }).toString().trim();
    const main = path.join(path.dirname(path.resolve(here, common)), 'tools', 'e2e', 'seed');
    if (fs.existsSync(main)) return main;
  } catch {}
  return local;
}

// Riot's names, into Locket's folder. For when there's no seed, as on GitHub after a patch: else the app downloads them in the
// middle of the first checks.
export async function fetchNames(home: string, files = ['champion.json', 'summoner.json', 'runesReforged.json']): Promise<void> {
  const cdn = 'https://ddragon.leagueoflegends.com';
  const get = async (p: string) => (await fetch(cdn + p, { signal: AbortSignal.timeout(20000) })).text();
  const v = JSON.parse(await get('/api/versions.json'))[0] as string;
  fs.mkdirSync(path.join(home, v), { recursive: true });
  await Promise.all(
    files.map(async (f) => {
      const b = await get(`/cdn/${v}/data/en_US/${f}`);
      JSON.parse(b);
      fs.writeFileSync(path.join(home, v, f), b);
    }),
  );
  fs.writeFileSync(path.join(home, 'patch.txt'), v);
}

// What League's files say for one setting, as overlay.rs reads it: `Name=value` on a line,
// or "name": {… "value": "…"} in PersistedSettings.json.
function setting(file: string | undefined, name: string): string | undefined {
  if (!file) return undefined;
  for (const l of file.split(/\r?\n/)) {
    const t = l.trim();
    if (t.startsWith(name + '=')) return t.slice(name.length + 1).trim();
  }
  const at = file.indexOf('"' + name + '"');
  if (at < 0) return undefined;
  const rest = file.slice(at + name.length + 2);
  const end = rest.indexOf('}');
  const v = rest.slice(0, end < 0 ? rest.length : end).split('"value"')[1];
  if (!v) return undefined;
  const q = v.split('"');
  return q.length >= 3 ? q[1] : undefined;
}

// Mirrors Screen::read in src/game/overlay.rs for the fields calibration cares about.
// `persistedNewer` says whether PersistedSettings.json was modified after game.cfg; when it
// was, its values win for GlobalScale and MirroredScoreboard. Width, Height and WindowMode
// belong to this PC and come from game.cfg alone.
export function parseGameCfg(cfgText: string, persistedText: string, persistedNewer: boolean): GameConfig {
  const either = (k: string): string | undefined => {
    const all = persistedNewer ? [persistedText, cfgText] : [cfgText, persistedText];
    for (const f of all) {
      const v = setting(f, k);
      if (v !== undefined) return v;
    }
    return undefined;
  };
  const num = (k: string): number | undefined => {
    const v = either(k);
    const n = v === undefined ? NaN : parseFloat(v);
    return Number.isFinite(n) ? n : undefined;
  };
  const side = (k: string): number | undefined => {
    const v = setting(cfgText, k);
    const n = v === undefined ? NaN : parseFloat(v);
    return Number.isFinite(n) && n >= 200 && n <= 20000 ? n : undefined;
  };
  return {
    width: side('Width'),
    height: side('Height'),
    windowMode: setting(cfgText, 'WindowMode'),
    globalScale: num('GlobalScale') ?? 0.0,
    mirroredScoreboard: num('MirroredScoreboard') === 1,
  };
}

// Reads Config/game.cfg and Config/PersistedSettings.json from a League directory, comparing
// mtimes like overlay.rs does.
export function readLeagueConfig(dir: string): GameConfig {
  const cfgPath = path.join(dir, 'Config', 'game.cfg');
  const perPath = path.join(dir, 'Config', 'PersistedSettings.json');
  let cfgText = '';
  let perText = '';
  let persistedNewer = false;
  try {
    cfgText = fs.readFileSync(cfgPath, 'utf8');
  } catch {}
  try {
    perText = fs.readFileSync(perPath, 'utf8');
    try {
      persistedNewer = fs.statSync(perPath).mtimeMs > fs.statSync(cfgPath).mtimeMs;
    } catch {
      persistedNewer = false;
    }
  } catch {}
  return parseGameCfg(cfgText, perText, persistedNewer);
}

// One read-only GET against the LCU or LiveClientData. Code 0 is nobody answering: the client
// closed or no game is running.
export function httpsJson(target: LcuTarget, p: string, method = 'GET', body?: unknown): Promise<HttpAnswer> {
  return new Promise((ok) => {
    const data = body === undefined ? undefined : JSON.stringify(body);
    const q = https.request(
      {
        host: target.host,
        port: target.port,
        path: p,
        method,
        rejectUnauthorized: false,
        agent: false,
        timeout: 8000,
        headers: {
          ...(target.auth ? { authorization: target.auth } : {}),
          ...(data !== undefined ? { 'content-type': 'application/json' } : {}),
        },
      },
      (r) => {
        let b = '';
        r.setEncoding('utf8');
        r.on('data', (d) => (b += d))
          .on('end', () => {
            let v: unknown = null;
            try {
              v = JSON.parse(b);
            } catch {}
            ok({ code: r.statusCode ?? 0, v });
          })
          .on('error', () => ok({ code: 0, v: null }));
      },
    );
    q.on('timeout', () => q.destroy());
    q.on('error', () => ok({ code: 0, v: null }));
    if (data !== undefined) q.write(data);
    q.end();
  });
}

// A LiveClientData target from a URL like https://127.0.0.1:2999.
export function liveTarget(url: string): LcuTarget {
  const u = new URL(url);
  return { host: u.hostname, port: +u.port || 2999, auth: null };
}
