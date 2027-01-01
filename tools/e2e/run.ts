// End to end: drives fake.ts and the real exe, checks what the client received. Run it with `./x.cmd e2e`.
import fs from 'node:fs';
import path from 'node:path';
import kit from './kit.ts';
import type { FakeState } from './types.ts';

const t = kit('data', false);
const { step, sleep, until, untilPs, check, ps, stop, start } = t;

const readJson = <T>(f: string, fb: T): T => {
  try {
    return JSON.parse(fs.readFileSync('data/locket/' + f, 'utf8'));
  } catch {
    return fb;
  }
};

// A debug build is much slower, so its CPU numbers say nothing, and nor do those of GitHub's machines; only release runs here measure them.
const fast = !/debug/.test(process.argv[2]!) && !process.env.CI;
let clock: ((id: number) => Promise<number>) | undefined;
let now: number | undefined;
const used = async () => {
  const w = (await ps())[0]!;
  return { ...w, cpu: await clock!(w.id) };
};
// These ask by the id that's known, so nothing else is counted.
const spent: [string, number][] = [];
const mark = async (n: string) => {
  if (!fast) return 0;
  const c = await clock!(now!);
  spent.push([n, c]);
  return c;
};
// One that starts while the last is still closing sees that Locket is running, and leaves.
const halt = async () => {
  await stop();
  await until((s) => !s.clients);
  await untilPs((p) => !p.length);
};
const mine = (s: FakeState) => s.pages.filter((p) => p.name.startsWith('Locket'));

// Declaring, banning and locking in with the real window and a mouse: what League gets, and that nothing goes there by itself.
const act = async () => {
  await stop();
  await until((s) => !s.clients);
  fs.writeFileSync('data/locket/window.json', '[960,1000]');
  fs.writeFileSync('data/locket/settings.json', '{"show":true}');
  // The presses go by place, so whom it suggests and how the page is laid out mustn't hang on what ran before.
  for (const f of ['builds', 'me.json', 'plan.json', 'picks.json']) fs.rmSync('data/locket/' + f, { recursive: true, force: true });
  // Darius beat them three times and Ornn twice, so there's somebody to ban.
  fs.writeFileSync(
    'data/locket/history.json',
    JSON.stringify([122, 122, 122, 516, 516, 86, 86].map((enemy, i) => ({ id: 900 + i, at: Math.floor(Date.now() / 1000) - (i + 1) * 86400, champion: 266, lane: 'top', enemy, won: enemy === 86, keystone: 8010, patch: '16.24' }))),
  );
  fs.mkdirSync('../../target/x', { recursive: true });
  const stage = await t.stage();
  const pic = async (n: string) => (await stage('shot', path.resolve('../../target/x/e2e-' + n + '.png'))) as import('./types.ts').StageWindow[];
  const press = async (x: number, y: number) => {
    await stage('click', x, y);
    await sleep(700);
  };
  const acts = async () => (await step('state')).acts;
  await stage('open', 1920, 1080);
  await step('lobby');
  start();
  await until((s) => s.clients === 1);
  await step('select?ban');
  await step('turn?for=declare');
  await untilPs((p) => p.length === 1 && p[0]!.mode === '--open');
  await until((s) => s.clients === 1);
  await sleep(3000);
  await step('hover?c=266');
  await sleep(4000);
  await step('hover?c=0');
  await sleep(1500);
  const box = (await pic('declare')).find((w) => w.what === 'RuneWindow');
  if (!box || box.w < 960 || box.h < 1000) throw Error('The presses need a window of 960x1000, so a screen of 1920x1080: ' + JSON.stringify(box));
  let a = await acts();
  check('hovering and your turn send nothing', !a.length, a);
  await press(60, 430);
  a = await acts();
  check('one press declares, and locks nothing in', String(a) === 'pick,266,false', a);
  await step('turn?for=ban');
  await sleep(1500);
  await press(60, 512);
  await pic('ban-ask');
  a = await acts();
  check('one press bans nobody', a.length === 1, a);
  await press(60, 512);
  a = await acts();
  check('Cancel stands where the first press was', a.length === 1, a);
  await press(60, 512);
  await press(200, 512);
  await pic('banned');
  a = await acts();
  check('asked and answered: one ban, of the one it named', a.length === 2 && String(a[1]) === 'ban,122,true', a);
  await step('turn?for=lock');
  await sleep(1500);
  await press(60, 430);
  await pic('lock-ask');
  await step('gone?c=266');
  await sleep(100);
  await press(200, 430);
  await pic('lost');
  a = await acts();
  check('banned under your finger: nothing is locked in', a.length === 2, a);
  await step('lobby');
  await step('select');
  await step('hover?c=266');
  await step('turn?for=lock');
  await sleep(2500);
  await press(60, 430);
  await press(200, 430);
  a = await acts();
  check('asked and answered: locked in', a.length === 3 && String(a[2]) === 'pick,266,true', a);
  const s = await until((s) => s.pages.some((p) => p.name === 'Locket: Aatrox Top'));
  check('and the build goes in as if you had done it in League', s.pages.some((p) => p.name === 'Locket: Aatrox Top'), s.pages);
  await stop();
};

// What the player does in League's own rune menu, followed by the real app.
const menu = async () => {
  await stop();
  await until((s) => !s.clients);
  const read = (f: string): Record<string, unknown> => {
    try {
      return JSON.parse(fs.readFileSync('data/locket/' + f, 'utf8'));
    } catch {
      return {};
    }
  };
  const want = async (f: () => boolean) => {
    for (let i = 0; i < 30 && !f(); i++) await sleep(200);
    return f();
  };
  for (const f of ['yours.json', 'chosen.json', 'page.json']) fs.rmSync('data/locket/' + f, { force: true });
  fs.writeFileSync('data/locket/settings.json', '{"runes":true,"items":true,"spells":false,"popup":false}');
  await step('room');
  await step('lobby');
  for (const p of mine(await step('state'))) await step('drop?id=' + p.id);
  start();
  await until((s) => s.clients === 1);
  const pick = async () => {
    await step('select');
    await step('hover?c=266');
    await step('lock');
    await step('foe?c=122');
    await until((s) => mine(s).length === 2, 12000);
    await sleep(700);
    return mine(await step('state'));
  };
  let [a, b] = await pick();
  const usual = String(a!.selectedPerkIds);
  await step('use?id=' + b!.id);
  check('another build selected in League is remembered', await want(() => !!read('chosen.json')['266-top'] && read('page.json').title === b!.name), read('chosen.json'));
  let s = await step('state');
  check('and its page is left as it was', mine(s).length === 2 && mine(s).find((p) => p.current)?.id === b!.id, s.pages);
  await step('use?id=' + a!.id);
  await want(() => !read('chosen.json')['266-top']);
  await step('drop?id=' + b!.id);
  await sleep(600);
  await step('tune?id=' + a!.id + '&at=1&to=9101');
  check('runes changed in League are your own build', await want(() => (read('yours.json')['266-top'] as { runes?: number[] })?.runes?.[1] === 9101 && read('chosen.json')['266-top'] === true), read('yours.json'));
  await step('name?id=' + a!.id + '&to=Locket:%20Zed%20killer');
  check('a name given in League is its name', await want(() => (read('yours.json')['266-top'] as { name?: string })?.name === 'Zed killer'), read('yours.json'));
  // The next game has it again, under its name.
  await step('lobby');
  for (const p of mine(await step('state'))) await step('drop?id=' + p.id);
  [a] = await pick();
  check('it is back in the next game', !!a && a.name === 'Locket: Zed killer' && a.selectedPerkIds[1] === 9101 && !!a.current, a);
  s = await step('state');
  check('and the usual build stands beside it', mine(s).some((p) => String(p.selectedPerkIds) === usual), s.pages);
  await step('drop?id=' + a!.id);
  check('deleted in League, deleted here', await want(() => !read('yours.json')['266-top'] && !read('chosen.json')['266-top']), read('yours.json'));
  await step('lobby');
  await stop();
};

// A build of your own made in Locket's window with a mouse and keys, and what League gets of it.
const own = async () => {
  await stop();
  await until((s) => !s.clients);
  for (const f of ['yours.json', 'chosen.json', 'page.json']) fs.rmSync('data/locket/' + f, { force: true });
  fs.writeFileSync('data/locket/window.json', '[960,1000]');
  fs.writeFileSync('data/locket/settings.json', '{"runes":true,"items":true,"spells":false,"show":true}');
  fs.mkdirSync('../../target/x', { recursive: true });
  const stage = await t.stage();
  const pic = async (n: string) => (await stage('shot', path.resolve('../../target/x/e2e-' + n + '.png'))) as import('./types.ts').StageWindow[];
  const press = async (x: number, y: number) => {
    await stage('click', x, y);
    await sleep(700);
  };
  await stage('open', 1920, 1080);
  await step('room');
  await step('lobby');
  for (const p of mine(await step('state'))) await step('drop?id=' + p.id);
  start();
  await until((s) => s.clients === 1);
  await step('select');
  await step('hover?c=266');
  await step('lock');
  await step('foe?c=122');
  await until((s) => mine(s).length === 2, 12000);
  await sleep(2500);
  const read = (f: string): any => {
    try {
      return JSON.parse(fs.readFileSync('data/locket/' + f, 'utf8'))['266-top'];
    } catch {
      return undefined;
    }
  };
  const on = async (): Promise<import('./types.ts').RunePage> => mine(await step('state')).find((p) => p.current) || ({} as import('./types.ts').RunePage);
  const want = async (f: () => Promise<boolean> | boolean) => {
    for (let i = 0; i < 30 && !(await f()); i++) await sleep(200);
    return !!(await f());
  };
  const usual = String((await on()).selectedPerkIds);
  await press(896, 472);
  check('the pencil makes a build of your own', await want(() => !!read('yours.json') && read('chosen.json') === true), read('yours.json'));
  await pic('own-edit');
  await press(78, 659);
  const rune = read('yours.json')?.runes?.[1];
  check('a press changes the rune', !!rune && String(rune) !== usual.split(',')[1], read('yours.json'));
  check('and League has it a moment later', await want(async () => (await on()).selectedPerkIds?.[1] === rune), await on());
  await press(740, 462);
  for (let i = 0; i < 16; i++) await stage('key', 8);
  await stage('type', 'Darius killer');
  await sleep(400);
  await pic('own-name');
  await stage('key', 13);
  check('the name typed here is the page\'s in League', await want(async () => (await on()).name === 'Locket: Darius killer'), { own: read('yours.json'), on: await on() });
  await press(902, 472);
  await pic('own-ask');
  check('one press deletes nothing', !!read('yours.json'));
  await press(902, 472);
  check(
    'the second does, here and in League, and the usual build is back',
    await want(async () => !read('yours.json') && !mine(await step('state')).some((p) => p.name.includes('Darius killer')) && String((await on()).selectedPerkIds) === usual),
    { own: read('yours.json'), on: await on() },
  );
  await pic('own-gone');
  await stop();
};

// League starts while the tray waits: the window opens. Closed by the player, it stays closed until League starts again.
const launch = async () => {
  await halt();
  fs.writeFileSync('data/locket/settings.json', '{"show":true}');
  await step('lobby');
  await step('close');
  start();
  await untilPs((p) => p.length === 1);
  await sleep(2000);
  let p = await ps();
  check('without League: only the tray', p.length === 1 && p[0]!.mode === '--tray', p);
  await step('launch');
  p = await untilPs((p) => p.length === 1 && p[0]!.mode === '--open', 10000);
  check('League starts: the window opens', p.length === 1 && p[0]!.mode === '--open', p);
  await halt();
  start();
  await until((s) => s.clients === 1);
  await step('cut');
  await sleep(500);
  await until((s) => s.clients === 1);
  await sleep(1500);
  p = await ps();
  check('League was open already, or hung up: the tray stays', p.length === 1 && p[0]!.mode === '--tray', p);
  await step('close');
  await sleep(5000);
  await step('launch');
  p = await untilPs((p) => p.length === 1 && p[0]!.mode === '--open', 10000);
  check('League starts again: so does the window', p.length === 1 && p[0]!.mode === '--open', p);
  await halt();
};

// Today's file of every build from our own site: a champion never picked before, with nothing saved and OP.GG out of reach.
const ahead = async () => {
  await halt();
  for (const f of ['builds', 'ahead.txt']) fs.rmSync('data/locket/' + f, { recursive: true, force: true });
  // The real lines of four champions, as of the patch this runs on, and enough others for a whole file.
  const real = fs.readFileSync('../../tests/opgg/all.txt', 'utf8').trim().split('\n').slice(1, -1);
  const lines = [...real, ...Array.from({ length: 250 }, (_, i) => `vs-${90000 + i}-top\t[[1,1,1]]`)];
  fs.writeFileSync('all.txt', [`1 5 ${fs.readFileSync('data/locket/patch.txt', 'utf8').trim()}`, ...lines, 'end ' + lines.length, ''].join('\n'));
  try {
    fs.writeFileSync('data/locket/settings.json', '{"popup":false}');
    await step('room');
    await step('lobby');
    for (const p of mine(await step('state'))) await step('drop?id=' + p.id);
    const env = { LOCKET_OPGG_URL: 'http://127.0.0.1:1', LOCKET_SHARED_URL: t.opggUrl() };
    const has = () => fs.existsSync('data/locket/ahead.txt');
    const count = async () => (await t.opgg()).all;
    start(['--tray'], env);
    await until((s) => s.clients === 1);
    for (let i = 0; i < 75 && !has(); i++) await sleep(200);
    check('every build comes by itself, in one file', has());
    await step('select');
    await step('hover?c=62');
    const from = Date.now();
    await step('lock');
    let s = await until((s) => mine(s).length && s.sets.itemSets.some((x) => x.title === 'Locket: Wukong Top'), 8000);
    console.log('never picked before, OP.GG down: imported after', Date.now() - from, 'ms');
    check(
      'a champion never picked before goes in with OP.GG down',
      mine(s).length === 1 && mine(s)[0]!.name === 'Locket: Wukong Top' && mine(s)[0]!.selectedPerkIds.length === 9 && !!mine(s)[0]!.current && s.sets.itemSets.some((x) => x.title === 'Locket: Wukong Top'),
      { pages: s.pages, sets: s.sets },
    );
    await step('lobby');
    await halt();
    start(['--tray'], env);
    await until((s) => s.clients === 1);
    await sleep(3000);
    const n = await count();
    check('and it comes once a day', n === 1, n);
    await halt();
  } finally {
    fs.rmSync('all.txt', { force: true });
    fs.rmSync('data/locket/ahead.txt', { force: true });
  }
};

// One game as a player has it, and one Locket throughout: for LOCKET_OTEL_FILE, as the other parts start it again and again. Only with ONLY=round.
const round = async () => {
  await halt();
  fs.writeFileSync('data/locket/settings.json', '{"show":true}');
  await step('lobby');
  start();
  await until((s) => s.clients === 1);
  await sleep(10000);
  await step('select');
  await untilPs((p) => p.length === 1 && p[0]!.mode === '--open');
  await until((s) => s.clients === 1);
  for (const c of [86, 22, 266]) {
    await step('hover?c=' + c);
    await sleep(2000);
  }
  await step('lock');
  await until((s) => mine(s).length > 0);
  await sleep(1500);
  await step('foe?c=122');
  const s = await until((s) => mine(s).length === 2, 12000);
  check('one game: both builds are in', mine(s).length === 2, s.pages);
  await sleep(3000);
  await step('game');
  await sleep(10000);
  await step('over');
  await sleep(5000);
  await step('lobby');
  await sleep(5000);
  await halt();
};

await t.run(async () => {
  // ONLY=core skips ahead/launch/menu/own/act; ONLY=launch,menu,own,act (or any comma-separated subset) runs just those.
  const only = process.env.ONLY ? process.env.ONLY.split(',') : null;
  const parts: Record<string, () => Promise<void>> = { ahead, launch, menu, own, act, round };
  if (only && !only.includes('core')) {
    for (const k of only) if (parts[k]) await parts[k]!();
    return;
  }
  // SIZE=640,720 opens the window that large.
  if (process.env.SIZE) fs.writeFileSync('data/locket/window.json', `[${process.env.SIZE}]`);
  fs.writeFileSync('data/locket/settings.json', '{"show":true}');
  if (fast) clock = await t.clock();
  start();
  let s = await until((s) => s.clients === 1);
  check('tray watcher connects', s.clients === 1, s);
  let p = await ps();
  check('one process, tray mode', p.length === 1 && p[0]!.mode === '--tray', p);
  {
    const has = () => {
      try {
        return fs.readdirSync('data/locket/builds').some((f) => f.startsWith('ranked-86-'));
      } catch {
        return false;
      }
    };
    for (let i = 0; i < 75 && !has(); i++) await sleep(200);
    check('idle: the mastery champion is ready before any pick', has());
    const h = readJson<{ champion: number; lane: string; enemy: number }[]>('history.json', []);
    check('games from before Locket are there, with lane and enemy', h.length === 2 && h.every((g) => g.champion === 86 && g.lane === 'top' && g.enemy === 516), h);
  }
  await step('select');
  p = await untilPs((p) => p.length === 1 && p[0]!.mode === '--open');
  check('champ select opens the window, watcher gone', p.length === 1 && p[0]!.mode === '--open', p);
  now = (p[0] || { id: 0 }).id;
  await mark('open');
  await until((s) => s.clients === 1);
  await step('hover?c=266');
  await sleep(2500);
  s = await step('state');
  check('hovering imports nothing', mine(s).length === 0, s.pages);
  await mark('hover');
  const shop = 'League/Config/Global/Recommended/';
  fs.mkdirSync(shop, { recursive: true });
  fs.writeFileSync(shop + '!!!blitz-0.json', '{"title":"Blitz: AP Mel"}');
  fs.writeFileSync(shop + 'RIOT_ItemSet_1.json', '{"title":"New Item Set"}');
  await step('lock');
  s = await until((s) => mine(s).length && s.sets.itemSets.length === 2 && s.spells[1] === 4);
  for (let i = 0; i < 20 && fs.existsSync(shop + '!!!blitz-0.json'); i++) await sleep(100);
  check("Blitz's leftover set is gone, the player's stays", String(fs.readdirSync(shop)) === 'RIOT_ItemSet_1.json', fs.readdirSync(shop));
  check('runes: 9 perks, current', mine(s).length === 1 && mine(s)[0]!.selectedPerkIds.length === 9 && !!mine(s)[0]!.current, s.pages);
  const runes0 = String(mine(s)[0]!.selectedPerkIds);
  check('own page and set kept', s.pages.some((p) => p.id === 1) && s.sets.itemSets.some((x) => x.title === 'My own set'), s);
  const set0 = s.sets.itemSets.find((x) => x.title === 'Locket: Aatrox Top') as { associatedChampions: number[]; blocks: { type: string; items: { id: string }[] }[]; uid: string } | undefined;
  const flat = (x: typeof set0) => (x ? x.blocks.flatMap((b) => b.items.map((i) => i.id)) : []);
  const before = flat(set0);
  const types = set0 ? set0.blocks.map((b) => b.type).join('|') : '';
  check(
    'item set for champion',
    !!set0 && set0.associatedChampions[0] === 266 && types === 'Starting Items|Core Build Order|Core Final Build|Situational items that are also good|Boots Options' && /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-8[0-9a-f]{3}-[0-9a-f]{12}$/.test(set0.uid) && before.includes('1055') && before.includes('2003') && before.length >= 12,
    s.sets,
  );
  check('flash stays on D', s.spells[0] === 4, s.spells);
  await mark('import');
  await step('foe?c=122');
  s = await until((s) => {
    const x = s.sets.itemSets.find((x) => x.title === 'Locket: Aatrox Top') as typeof set0;
    return x && flat(x).some((id) => !before.includes(id));
  }, 12000);
  s = await until((s) => mine(s).length === 2 && !!mine(s)[0]!.current, 4000);
  await sleep(800);
  s = await step('state');
  {
    const [a, b] = mine(s);
    check(
      'the enemy laner adds items to the set, runes untouched',
      s.sets.itemSets.some((x) => x.title === 'Locket: Aatrox Top' && flat(x as unknown as typeof set0).some((id) => !before.includes(id))) && a!.name === 'Locket: Aatrox Top' && !!a!.current && String(a!.selectedPerkIds) === runes0,
      { sets: s.sets, log: s.log },
    );
    check('another build of the champion stands beside it', !!b && b.name.startsWith('Locket: Aatrox ') && b.selectedPerkIds.length === 9 && String(b.selectedPerkIds) !== runes0 && !b.current && s.pages.some((p) => p.id === 1), s.pages);
  }
  await mark('enemy');
  await step('clear');
  await step('spam');
  await sleep(800);
  s = await step('state');
  check('repeated events do nothing', s.log.length === 0, s.log);
  const opened = await mark('repeated events');
  if (fast) console.log('window cpu s by step:', spent.map(([n, c], i) => n + ' ' + (c - (i ? spent[i - 1]![1] : 0)).toFixed(2)).join(', '));
  if (fast) {
    const a = await used();
    const got = t.fetched();
    await sleep(13000);
    let b = await used();
    const played = b.cpu - a.cpu;
    await sleep(5000);
    let c = await used();
    // A mouse moving over the window makes it draw, so somebody at the PC gets it two more tries.
    for (let n = 0; n < 2 && c.cpu - b.cpu >= 0.05; n++) {
      b = c;
      await sleep(5000);
      c = await used();
    }
    console.log('window', c, 'startup+import cpu s:', opened.toFixed(3), 'pictures downloaded:', got, 'lane scenes cpu s:', played.toFixed(3), 'idle cpu s over 5 s:', (c.cpu - b.cpu).toFixed(3));
    // The first pick of a champion downloads its pictures, which costs more.
    if (got < 5) check('opening and importing takes under 0.7 s of processor time', opened < 0.7, opened);
    check('the window rests once the lane scenes have played', c.cpu - b.cpu < 0.05, c.cpu - b.cpu);
  }
  await step('game');
  await sleep(1500);
  p = await ps();
  check('game start: the window stays', p.length === 1 && p[0]!.mode === '--open', p);
  {
    const l = readJson<[number, string][]>('picks.json', []);
    check('the game is remembered', l.length === 1 && l[0]![0] === 266 && l[0]![1] === 'top', l);
  }
  {
    const p = readJson<{ champion: number; enemy: number; max: unknown[] }>('plan.json', {} as { champion: number; enemy: number; max: unknown[] });
    check('the plan for the panel is saved', p.champion === 266 && p.enemy === 122 && p.max.length === 3, p);
  }
  s = await until((s) => ['ranked-stats/p-me', 'ranked-stats/p-foe0', 'lol/p-foe0/matches', 'lol/current-summoner/matches'].every((x) => s.log.some((l) => l.endsWith(x))), 8000);
  check('ranks for the loading screen are looked up', s.log.some((l) => l.endsWith('ranked-stats/p-foe0')), s.log);
  {
    const seen = fs.readdirSync('data/locket', { recursive: true }).filter((f) => /json|txt/.test(f.toString())).some((f) => {
      try {
        return /p-foe|Someone/.test(fs.readFileSync('data/locket/' + f, 'utf8'));
      } catch {
        return false;
      }
    });
    check('nobody else is written down', !seen);
  }
  await until((s) => s.clients === 1);
  const quiet = async (who: string) => {
    if (!fast) return;
    const a = await used();
    await sleep(15000);
    const b = await used();
    console.log('in game (' + who + ')', b, 'cpu seconds used over 15 s:', (b.cpu - a.cpu).toFixed(3));
  };
  await quiet('window');
  await stop();
  await until((s) => !s.clients);
  start();
  await until((s) => s.clients === 1);
  await quiet('tray');
  start([]);
  p = await untilPs((p) => p.length === 1 && p[0]!.mode === '--open');
  check('opened during a game, the window stays', p.length === 1 && p[0]!.mode === '--open', p);
  await step('over');
  {
    const has = () => {
      try {
        return JSON.parse(fs.readFileSync('data/locket/history.json', 'utf8')).filter((g: { id: number }) => g.id === 500);
      } catch {
        return [];
      }
    };
    for (let i = 0; i < 40 && !has().length; i++) await sleep(200);
    const h = has();
    const t = JSON.stringify(h);
    check(
      'the result is kept: champion, lane, enemy, won, early killer, items, length; no names',
      h.length === 1 && String(h[0].items) === '6692,3047' && h[0].minutes === 30 && h[0].champion === 266 && h[0].lane === 'top' && h[0].enemy === 122 && h[0].won === true && String(h[0].early) === '122' && !/Someone|Me/.test(t),
      h,
    );
  }
  await step('lobby');
  await step('select');
  await step('mates?c=64,222');
  await step('hover?c=266');
  {
    const pairs = async () => (await t.opgg()).asked.filter((a) => a.startsWith('lol_get_champion_synergies'));
    for (let i = 0; i < 40 && (await pairs()).length < 2; i++) await sleep(200);
    const p = await pairs();
    check('who goes well with each teammate is asked for', p.length === 2 && /LEE_SIN/.test(p.join()) && /JINX/.test(p.join()), p);
  }
  await step('lobby');
  await step('select?mode=ARAM&pos=');
  await until((s) => s.clients === 1);
  await step('hover?c=22');
  s = await until((s) => mine(s).length === 1 && mine(s)[0]!.name === 'Locket: Ashe ARAM');
  check('ARAM imports without a lock; old page replaced', mine(s).length === 1 && mine(s)[0]!.name === 'Locket: Ashe ARAM', s.pages);
  await step('lobby');
  await step('full');
  await step('select');
  await sleep(800);
  await step('hover?c=145');
  await step('lock');
  {
    const t = Date.now();
    s = await until((s) => s.sets.itemSets.some((x) => x.title.includes("Kai'Sa")), 8000);
    console.log('new champion, not saved: imported after', Date.now() - t, 'ms');
    await sleep(500);
    s = await step('state');
  }
  check('full rune pages: own page untouched, items still set', s.pages.length === 1 && s.pages[0]!.id === 1 && s.sets.itemSets.some((x) => x.title.includes("Kai'Sa")), s);
  // A custom game: champ select shows no enemy, and the running game says who it is.
  fs.rmSync('data/locket/plan.json', { force: true });
  await step('room');
  await step('lobby');
  await step('select');
  await step('hover?c=266');
  await step('lock');
  await until((s) => mine(s).length);
  await step('game');
  {
    const plan = () => readJson<{ champion: number; enemy: number }>('plan.json', {} as { champion: number; enemy: number });
    for (let i = 0; i < 60 && !(plan().champion === 266 && plan().enemy === 122); i++) await sleep(200);
    check('an enemy champ select never showed is in the plan once the game is', plan().champion === 266 && plan().enemy === 122, plan());
  }
  for (const p of mine(await step('state'))) await step('drop?id=' + p.id);
  await halt();
  fs.writeFileSync('data/locket/settings.json', '{"runes":true,"items":true,"spells":false,"popup":false}');
  await step('lobby');
  start();
  await until((s) => s.clients === 1);
  s = await step('state');
  await step('room');
  await step('select');
  await step('hover?c=22');
  await step('lock');
  s = await until((s) => mine(s).length);
  p = await ps();
  check('popup off: tray imports by itself, no window', mine(s).length === 1 && p.length === 1 && p[0]!.mode === '--tray', { p, pages: s.pages });
  // A: room for another page: post the new one first, then delete older Locket pages.
  await until((s) => s.sets.itemSets.some((x) => x.title === 'Locket: Ashe Top'), 3000);
  const oldA = mine(await step('state'))[0]!.id;
  await step('clear');
  await step('lobby');
  await step('select');
  await step('hover?c=145');
  await step('lock');
  s = await until((s) => mine(s).length === 1 && mine(s)[0]!.name.includes("Kai'Sa") && s.log.some((x) => x.startsWith('DELETE ')), 6000);
  {
    const m = mine(s)[0] || ({} as import('./types.ts').RunePage);
    const iPost = s.log.indexOf('POST /lol-perks/v1/pages');
    const iDel = s.log.findIndex((x) => x.startsWith('DELETE /lol-perks/v1/pages/'));
    check('A: room: new rune page posted before old one deleted', iPost >= 0 && iDel > iPost && s.log[iDel] === 'DELETE /lol-perks/v1/pages/' + oldA && m.id !== oldA && !!m.current && !!m.isValid && s.pages.some((p) => p.id === 1), s.log);
  }
  const idA = mine(s)[0]!.id;
  // B: no room: update the Locket page in place, then select it; no delete.
  await step('pack');
  await step('clear');
  await step('lobby');
  await step('select');
  await step('hover?c=266');
  await step('lock');
  s = await until((s) => mine(s).some((p) => p.name === 'Locket: Aatrox Top') && s.log.includes('PUT /lol-perks/v1/currentpage'), 6000);
  {
    const m = mine(s);
    const pg = m[0] || ({} as import('./types.ts').RunePage);
    const iPut = s.log.indexOf('PUT /lol-perks/v1/pages/' + pg.id);
    const iCur = s.log.indexOf('PUT /lol-perks/v1/currentpage');
    check('B: full: Locket page updated then selected, no delete', m.length === 1 && pg.id === idA && !!pg.selectedPerkIds && pg.selectedPerkIds.length === 9 && !!pg.current && !!pg.isValid && iPut >= 0 && iCur > iPut && !s.log.some((x) => x.startsWith('DELETE ') || x.startsWith('POST ')), s.log);
  }
  const idB = (mine(s)[0] || ({} as import('./types.ts').RunePage)).id;
  // C: player edited the page; same champion and lane again keeps the edit and only selects it.
  await step('edit');
  await step('clear');
  await step('lobby');
  await step('select');
  await step('hover?c=266');
  await step('lock');
  s = await until((s) => s.log.includes('PUT /lol-perks/v1/currentpage'), 6000);
  {
    const pg = mine(s)[0] || ({} as import('./types.ts').RunePage);
    check('C: edited Locket page kept, only selected', pg.id === idB && pg.name === 'Locket: Aatrox Top' && !!pg.selectedPerkIds && pg.selectedPerkIds[1] === 9999 && s.log.includes('PUT /lol-perks/v1/currentpage') && !s.log.some((x) => x.startsWith('PUT /lol-perks/v1/pages/') || x.startsWith('POST ') || x.startsWith('DELETE ')), { pg, log: s.log });
  }
  // D: creating a page fails: previous Locket page stays, item set still imported.
  await step('room');
  await step('norunes');
  await step('clear');
  await step('lobby');
  await step('select');
  await step('hover?c=22');
  await step('lock');
  s = await until((s) => s.log.includes('POST /lol-perks/v1/pages') && s.sets.itemSets.some((x) => x.title === 'Locket: Ashe Top'), 6000);
  await step('runes');
  {
    const old = s.pages.find((p) => p.id === idB);
    check('D: failed new page keeps old page, item set still set', !!old && old.name === 'Locket: Aatrox Top' && !!old.selectedPerkIds && old.selectedPerkIds[1] === 9999 && s.log.includes('POST /lol-perks/v1/pages') && s.log.includes('PUT /lol-item-sets/v1/item-sets/42/sets') && !s.log.some((x) => x.startsWith('DELETE ')) && s.sets.itemSets.some((x) => x.title === 'Locket: Ashe Top'), { old, log: s.log, sets: s.sets });
  }
  // E: Swiftplay is prepared in the lobby, both champions, and the game deals one of them.
  await step('lobby');
  await step('clear');
  await step('swift');
  {
    const runes = (x: { perks: string }) => (JSON.parse(x.perks) as { perkIds: number[] }).perkIds;
    const both = ['Locket: Aatrox Top', "Locket: Kai'Sa Bot"];
    s = await until((s) => !!s.two && s.two.every((x) => runes(x).length === 9), 12000);
    await sleep(500);
    s = await step('state');
    check('E: Swiftplay: both champions have their runes and items, no rune page touched', s.two!.every((x) => runes(x).length === 9) && s.two![0]!.skinId === 266000 && both.every((t) => s.sets.itemSets.some((x) => x.title === t)) && s.sets.itemSets.some((x) => x.title === 'My own set') && !s.log.some((x) => /perks\/v1/.test(x) && !x.startsWith('GET')), { two: s.two, sets: s.sets.itemSets.map((x) => x.title), log: s.log });
    const plan = () => readJson<{ champion: number; lane: string; enemy: number; partner: number; or?: boolean }>('plan.json', {} as { champion: number; lane: string; enemy: number; partner: number });
    await step('deal?c=412,222');
    await sleep(300);
    await step('game');
    for (let i = 0; i < 40 && plan().enemy !== 222; i++) await sleep(200);
    const p = plan();
    check('E: the plan is for the champion that was dealt, against both of the bot lane', p.champion === 145 && p.lane === 'adc' && p.enemy === 222 && p.partner === 412 && !p.or, p);
  }
  await halt();
  // The same champion again with OP.GG out of reach: the saved build has to do.
  for (const f of fs.readdirSync('data/locket/builds')) fs.writeFileSync('data/locket/builds/' + f, fs.readFileSync('data/locket/builds/' + f, 'utf8').replace(/^\d+/, (t) => String(+t - 3 * 86400)));
  await step('lobby');
  for (const x of (await step('state')).pages.filter((p) => p.name.startsWith('Locket'))) await step('drop?id=' + x.id);
  start(['--tray'], { LOCKET_OPGG_URL: 'http://127.0.0.1:1' });
  await until((s) => s.clients === 1);
  await step('select');
  await step('hover?c=22');
  await step('lock');
  s = await until((s) => mine(s).length);
  check('OP.GG down: imports the saved build', mine(s).length === 1 && mine(s)[0]!.name === 'Locket: Ashe Top', s.pages);
  // F: accepting matches, from the tray.
  {
    const took = (s: FakeState) => s.log.filter((l) => l === 'POST /lol-matchmaking/v1/ready-check/accept').length;
    const tray = async (on: boolean) => {
      await stop();
      await until((s) => !s.clients);
      fs.writeFileSync('data/locket/settings.json', `{"popup":false,"accept":${on}}`);
      await step('lobby');
      await step('clear');
      start();
      await until((s) => s.clients === 1);
    };
    await tray(false);
    await step('found');
    await sleep(4500);
    s = await step('state');
    check('F: off: a match is left to the player', !took(s), s.log);
    await tray(true);
    await step('found?said=Declined');
    await sleep(4500);
    s = await step('state');
    check('F: declined stays declined', !took(s), s.log);
    await step('lobby');
    await step('found');
    await sleep(1000);
    s = await step('state');
    check('F: the player has a moment to answer', !took(s), s.log);
    s = await until(took, 5000);
    check('F: then it is accepted, once', took(s) === 1, s.log);
  }
  if (!only) {
    await ahead();
    await launch();
    await menu();
    await own();
    await act();
  }
});
