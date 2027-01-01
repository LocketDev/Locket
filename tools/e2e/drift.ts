// Whether the real League still answers the way fake.ts does: after a patch, with the client open.
//   node tools/e2e/drift.ts         what can be asked right now
//   node tools/e2e/drift.ts watch   until the client closes, so also the lobby, champ select, the game and its result
// It only reads. It says which fields are gone, by the names fake.ts has for them: never a value, so no player's name.
import fs from 'node:fs';
import path from 'node:path';
import { spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { leagueDir, readLockfile, httpsJson, liveTarget } from './league.ts';
import type { HttpAnswer, LcuTarget } from './types.ts';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(HERE, '../..');
const home = root + '/target/x/drift';
const watch = process.argv[2] === 'watch';
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

// Fields League leaves out until there's something to say.
const OPTIONAL = ['game-settings.HUD.MinimapEnableAllTimers'];

const client = (dir: string): LcuTarget | null => {
  const lock = readLockfile(dir);
  if (!lock) return null;
  return { host: '127.0.0.1', port: lock.port, auth: lock.auth };
};

const kind = (v: unknown): string => (v === null || v === undefined ? 'nothing' : Array.isArray(v) ? 'list' : typeof v);
// Runes in a lobby are text inside the text.
const open = (v: unknown): unknown => {
  if (typeof v === 'string' && v[0] === '{') {
    try {
      return JSON.parse(v);
    } catch {}
  }
  return v;
};

// `ours` and `theirs` are every value seen in one place, so a field only has to be in one entry of a list.
function compare(ours: unknown[], theirs: unknown[], at: string, bad: string[]): void {
  const o = ours.map(open).filter((v) => kind(v) !== 'nothing');
  const t = theirs.map(open).filter((v) => kind(v) !== 'nothing');
  if (!o.length || !t.length) return;
  const want = kind(o[0]);
  const got = t.filter((v) => kind(v) === want);
  if (!got.length) {
    bad.push(`${at}: ${want} in fake.ts, ${kind(t[0])} in League`);
    return;
  }
  if (want === 'list') {
    const a = (o as unknown[][]).flat();
    const b = (got as unknown[][]).flat();
    // Each kind of event has its own fields.
    if (a.some((e) => e && typeof e === 'object' && 'EventName' in e)) {
      for (const n of new Set(a.map((e) => (e as { EventName: string }).EventName)))
        compare(
          a.filter((e) => (e as { EventName: string }).EventName === n),
          b.filter((e) => e && typeof e === 'object' && (e as { EventName: string }).EventName === n),
          `${at}[${n}]`,
          bad,
        );
      return;
    }
    compare(a, b, at + '[]', bad);
  } else if (want === 'object') {
    for (const k of new Set(o.flatMap((x) => Object.keys(x as object)))) {
      const p = at + '.' + k;
      if (got.some((x) => k in (x as object))) compare(o.map((x) => (x as Record<string, unknown>)[k]), got.map((x) => (x as Record<string, unknown>)[k]), p, bad);
      else if (!OPTIONAL.some((opt) => p.endsWith(opt))) bad.push(`${p}: not in League any more`);
    }
  }
}

// What can be asked in each phase, and what the fake has to go through to be there too.
const ALWAYS = [
  '/lol-gameflow/v1/gameflow-phase',
  '/lol-summoner/v1/current-summoner',
  '/lol-perks/v1/pages',
  '/lol-perks/v1/inventory',
  '/lol-item-sets/v1/item-sets/ID/sets',
  '/lol-champion-mastery/v1/local-player/champion-mastery',
  '/lol-ranked/v1/current-ranked-stats',
  '/lol-ranked/v1/ranked-stats/PUUID',
  '/lol-match-history/v1/products/lol/PUUID/matches?begIndex=0&endIndex=19',
  '/lol-game-settings/v1/game-settings',
];
const PHASES: Record<string, { ask: string[]; steps: string[] }> = {
  Lobby: { ask: ['/lol-lobby/v2/lobby'], steps: ['lobby'] },
  Swiftplay: { ask: ['/lol-lobby/v2/lobby', '/lol-lobby/v1/lobby/members/localMember/player-slots'], steps: ['swift'] },
  ChampSelect: { ask: ['/lol-champ-select/v1/session', '/lol-champ-select/v1/pickable-champion-ids'], steps: ['select', 'hover?c=266', 'foe?c=122'] },
  InProgress: { ask: ['/lol-gameflow/v1/session', '/liveclientdata/allgamedata', '/liveclientdata/activeplayer'], steps: ['ten', 'start', 'game'] },
  EndOfGame: { ask: ['/lol-end-of-game/v1/eog-stats-block'], steps: ['select', 'hover?c=266', 'foe?c=122', 'over'] },
};

(async () => {
  const dir = leagueDir();
  let real = client(dir);
  if (!real || !(await httpsJson(real, ALWAYS[0]!)).code) {
    console.log("League's client isn't open, so there is nothing to compare with");
    process.exit(75);
  }
  for (const f of ['key.pem', 'cert.pem'])
    if (!fs.existsSync(HERE + '/' + f)) {
      console.log('no certificate yet: run ./x.cmd e2e once');
      process.exit(75);
    }
  // In a folder of its own, so it can run beside e2e.
  fs.rmSync(home, { recursive: true, force: true, maxRetries: 5 });
  fs.mkdirSync(home + '/League', { recursive: true });
  for (const f of ['key.pem', 'cert.pem']) fs.copyFileSync(HERE + '/' + f, home + '/' + f);
  const child = spawn(process.execPath, [HERE + '/fake.ts'], { cwd: home, stdio: ['ignore', 'pipe', 'inherit'] });
  process.on('exit', () => child.kill());
  for (const s of ['SIGINT', 'SIGTERM'] as const) process.on(s, () => process.exit(1));
  await new Promise<void>((ok, no) => {
    child.stdout!.once('data', () => ok());
    child.once('exit', () => no(Error("fake.ts didn't start")));
  });
  const fake = client(home + '/League')!;
  const game = process.env.LOCKET_GAME_URL ? +new URL(process.env.LOCKET_GAME_URL).port : 2999;
  await httpsJson(fake, '/lol-perks/v1/pages', 'POST', { name: 'Locket', primaryStyleId: 8000, subStyleId: 8400, selectedPerkIds: [8010], current: true });

  // The last look at an answer counts: some only fill up after a moment.
  const found = new Map<string, string[]>();
  async function look(paths: string[]) {
    const who = (c: LcuTarget) => httpsJson(c, '/lol-summoner/v1/current-summoner').then((r) => (r.v || {}) as { puuid: string; summonerId: number });
    const [a, b] = [await who(fake), await who(real!)];
    for (const p of paths) {
      const live = p.startsWith('/live');
      const fill = (me: { puuid: string; summonerId: number }) => p.replace('PUUID', me.puuid).replace('ID', String(me.summonerId));
      const name = p.split('?')[0]!.replace(/^\/(lol-)?/, '');
      const ours = await httpsJson(fake, fill(a));
      const theirs = await httpsJson(live ? { host: '127.0.0.1', port: game, auth: null } : real!, fill(b));
      const bad: string[] = [];
      if (ours.code !== 200) throw Error('fake.ts has no ' + p);
      // No game data is a game that's still loading. Closing the client is no change either.
      if (!theirs.code || (live && theirs.code !== 200)) continue;
      if (theirs.code !== 200) bad.push(`${name}: League answers ${theirs.code}`);
      else compare([ours.v], [theirs.v], name, bad);
      found.set(name, bad);
    }
  }
  await look(ALWAYS);
  const seen = new Set<string>();
  let was = '';
  let next = 0;
  while (true) {
    real = client(dir) || real;
    const r = await httpsJson(real!, ALWAYS[0]!);
    if (!r.code) break;
    let phase = r.v as string;
    if (phase === 'Lobby') {
      const l = (await httpsJson(real!, '/lol-lobby/v2/lobby')).v as { gameConfig?: { gameMode?: string } } | null;
      if (l && l.gameConfig && l.gameConfig.gameMode === 'SWIFTPLAY') phase = 'Swiftplay';
    }
    const now = PHASES[phase];
    if (now && (phase !== was || Date.now() > next)) {
      if (phase !== was) for (const s of now.steps) await httpsJson(fake, '/_do/' + s);
      await look(now.ask);
      // Gone on in between: what was asked last says nothing.
      const after = (await httpsJson(real!, ALWAYS[0]!)).v;
      if (after !== r.v) for (const p of now.ask) found.delete(p.replace(/^\/(lol-)?/, ''));
      else seen.add(phase);
      next = Date.now() + 30000;
    }
    was = phase;
    if (!watch) break;
    await sleep(3000);
  }
  const bad = [...found.values()].flat();
  for (const b of bad) console.log('CHANGED', b);
  console.log(`${found.size} answers compared (${[...found.keys()].join(', ')})`);
  const missed = Object.keys(PHASES).filter((p) => !seen.has(p));
  if (missed.length) console.log('not seen:', missed.join(', '));
  console.log(bad.length ? bad.length + ' CHANGED: check what src/ reads, then make fake.ts the same' : 'ALL THE SAME');
  process.exit(bad.length ? 1 : 0);
})().catch((e) => {
  console.error(e);
  process.exit(1);
});
