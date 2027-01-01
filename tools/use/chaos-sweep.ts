// Plays the bad moments of chaos-scenarios.ts against the fake League client and OP.GG, and checks what the player sees and what League gets.
// Run via `./x.cmd use chaos-sweep [--filter <pat>] [--stay] [--json] [--sizes 960x1000,640x720,1920x1040]`
// --stay leaves Locket as it was at the end, or at the first failure, for `./x.cmd use look`. --no-hidden runs on this desktop, as CI does.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { CHAOS_SCENARIOS } from './chaos-scenarios.ts';
import { askForGame } from './daemon.ts';
import { DAEMON_LOG, ROOT, SESSION, post, readSession, running, startSession } from './session.ts';
import type { AuditResult, ChaosScenario, ChaosScenarioResult, ChaosStep, ChaosStepFailure, FakeState, TreeElement, TreePayload } from '../e2e/types.ts';

const OUT = path.join(ROOT, 'target', 'x', 'chaos');
const HOME = '960x1000';

export interface ChaosOptions {
  exe: string;
  filter: string;
  sizes: string[];
  stay: boolean;
  json: boolean;
  hidden: boolean;
}

export function parseChaosArgs(argv: string[]): ChaosOptions {
  const opts: ChaosOptions = { exe: path.join(ROOT, 'target', 'debug', 'locket.exe'), filter: '', sizes: [HOME, '640x720', '1920x1040'], stay: false, json: false, hidden: true };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i]!;
    const value = () => {
      const v = argv[++i];
      if (!v || v.startsWith('--')) throw new Error(`${a} needs a value`);
      return v;
    };
    if (a === '--exe') opts.exe = path.resolve(value());
    else if (a === '--filter') opts.filter = value();
    else if (a === '--sizes') opts.sizes = value().split(',');
    else if (a === '--stay') opts.stay = true;
    else if (a === '--json') opts.json = true;
    else if (a === '--no-hidden') opts.hidden = false;
    else throw new Error(`unknown option ${a}`);
  }
  for (const s of opts.sizes) if (!/^\d{3,4}x\d{3,4}$/.test(s)) throw new Error(`a size looks like ${HOME}, not "${s}"`);
  return opts;
}

const shown = (tree: TreePayload): TreeElement[] =>
  (tree.elements || []).filter((e) => !e.exiting && Math.min(e.opacity ?? 1, e.layerOpacity ?? 1) > 0.05 && !!e.rect && e.rect[2]! > 0.5 && e.rect[3]! > 0.5);

/** What can be read, or is read out, top to bottom as it's in the tree. What's fading out isn't there any more. */
export function visibleTexts(tree: TreePayload): string[] {
  return [...new Set(shown(tree).flatMap((e) => [e.text, e.label]).filter((t): t is string => !!t?.trim()))];
}

export function treeHas(tree: TreePayload, needle: string): boolean {
  return visibleTexts(tree).some((t) => t.includes(needle));
}

/** The still, empty cards in the shape of a build, while there's none yet. */
export function treeHasLoadingCards(tree: TreePayload): boolean {
  const cards = shown(tree).filter((e) => !e.text && !e.label && !e.key && !!e.fill && Math.abs(e.rect![3]! - 230) < 1 && e.rect![2]! >= 180);
  return !treeHas(tree, 'Buy in order') && cards.length >= 2;
}

export function describeStep(s: ChaosStep): string {
  if ('lcu' in s) return `League: ${s.lcu}`;
  if ('opgg' in s) return `OP.GG: ${s.opgg}`;
  if ('see' in s) return `see "${s.see}"`;
  if ('gone' in s) return `no longer see "${s.gone}"`;
  if ('loadingCards' in s) return 'see the empty cards of a build on its way';
  if ('league' in s) return s.why;
  return `look at it (${s.look})`;
}

export function formatFailure(f: ChaosStepFailure): string {
  return [`FAIL ${f.scenario}, step ${f.step}: ${f.what}`, `  found: ${f.found}`, ...(f.picture ? [`  picture: ${f.picture}`] : []), `  again: ./x.cmd use chaos-sweep --filter ${f.scenario} --stay`].join('\n');
}

class Failed extends Error {
  picture: string | null = null;
}
const pause = (ms: number) => new Promise((r) => setTimeout(r, ms));

async function ask(endpoint: string, payload: Record<string, unknown> = {}): Promise<Record<string, unknown>> {
  const s = readSession();
  if (!s) throw new Failed(`the session ended: see ${DAEMON_LOG}`);
  const { status, json } = await post(s.port, endpoint, payload);
  const crash = (json.perfWarnings as string[] | undefined)?.find((w) => /panicked/i.test(w));
  if (crash) throw new Failed(`Locket crashed: ${crash}`);
  if (json.exited) throw new Failed(`Locket ended: ${JSON.stringify(json.exited)}`);
  if (status !== 200) throw new Failed(`${endpoint}: ${json.error ?? status}`);
  return json;
}

/** Asks five times a second until it's so. What it was last is what's reported. */
async function until(within: number, look: () => Promise<string | null>) {
  const end = Date.now() + within;
  while (true) {
    const wrong = await look();
    if (wrong === null) return;
    if (Date.now() >= end) throw new Failed(`${wrong} (after ${within / 1000} s)`);
    await pause(200);
  }
}

async function onScreen(within: number, right: (t: TreePayload) => boolean) {
  await until(within, async () => {
    const tree = (await ask('/tree')).tree as TreePayload;
    return right(tree) ? null : visibleTexts(tree).join(' | ').slice(0, 700) || 'an empty window';
  });
}

async function picture(name: string): Promise<string | null> {
  try {
    const { snap } = await ask('/look', { a11y: false, snap: name });
    fs.mkdirSync(OUT, { recursive: true });
    const file = path.join(OUT, `${name}.png`);
    fs.copyFileSync(snap as string, file);
    fs.rmSync(snap as string);
    return file;
  } catch {
    return null;
  }
}

async function resize(size: string) {
  const [width, height] = size.split('x').map(Number);
  return ask('/resize', { width, height });
}

async function play(step: ChaosStep, tag: string, sizes: string[]) {
  const within = 'within' in step && step.within ? step.within : 8000;
  if ('lcu' in step) await ask('/lcu', { step: step.lcu, waitMs: step.waitMs ?? 50 });
  else if ('opgg' in step) await ask('/chaos', { query: step.opgg });
  else if ('see' in step) await onScreen(within, (t) => treeHas(t, step.see));
  else if ('gone' in step) await onScreen(within, (t) => !treeHas(t, step.gone));
  else if ('loadingCards' in step) await onScreen(within, treeHasLoadingCards);
  else if ('league' in step)
    await until(within, async () => {
      const s = (await ask('/lcu', { step: 'state', waitMs: 0 })).lcu as FakeState;
      if (step.league(s)) return null;
      return JSON.stringify({ phase: s.phase, clients: s.clients, pages: s.pages.map((p) => [p.name, p.selectedPerkIds.length, !!p.current]), sets: s.sets.itemSets.map((x) => x.title) });
    });
  else {
    for (const size of step.sizes ?? sizes) {
      const { errors } = (await resize(size)).audit as AuditResult;
      if (!errors.length) continue;
      const f = new Failed(`at ${size}: ${errors.map((e) => `[${e.kind}] ${e.detail}`).join('; ')}`);
      f.picture = await picture(`${tag}-${step.look}-${size}`);
      throw f;
    }
    await resize(HOME);
  }
}

/**
 * The icons of whom the scenarios play come first, as a player who uses Locket has them. Without saved ones, as on GitHub after a
 * patch, a debug build of Rune now and then stops itself when the window changes size while they're still coming in.
 */
async function icons() {
  await ask('/restart', { saved: 'none', size: HOME });
  for (const [step, item] of [['select?pos=top'], ['hover?c=266', 'Eclipse'], ['hover?c=145', 'Muramana'], ['swap?pos=bottom', 'Kraken Slayer'], ['lock', 'Imported']]) {
    await ask('/lcu', { step, waitMs: 50 });
    if (item) await onScreen(20000, (t) => treeHas(t, item));
  }
  let [had, since] = [-1, Date.now()];
  for (const end = Date.now() + 60000; Date.now() < end && Date.now() - since < 2000; await pause(200)) {
    const now = (await running())?.icons as number;
    if (now !== had) [had, since] = [now, Date.now()];
  }
}

/** A crashed Locket writes how it got there to the log first, which takes some seconds. */
async function ended() {
  for (let i = 0; i < 100; i++) {
    const s = await running();
    if (!s || s.exited) return;
    await pause(200);
  }
}

async function run(s: ChaosScenario, sizes: string[]): Promise<ChaosScenarioResult> {
  const from = Date.now();
  let [at, what] = [0, 'start'];
  let failure: ChaosStepFailure | null = null;
  try {
    await ask('/restart', { saved: s.saved, size: HOME });
    for (const step of s.steps) {
      [at, what] = [at + 1, describeStep(step)];
      await play(step, s.name, sizes);
    }
  } catch (e) {
    const found = (e as Error).message;
    const crash = found.startsWith('Locket crashed');
    if (crash) await ended();
    failure = { scenario: s.name, step: at, what, found: crash ? `${found} (the rest is in ${DAEMON_LOG})` : found, picture: crash ? null : (e as Failed).picture ?? (await picture(`${s.name}-${at}`)) };
  }
  return { name: s.name, secs: (Date.now() - from) / 1000, failure };
}

const gameIsOn = () => new Promise<boolean>(askForGame);

async function main(): Promise<number> {
  const opts = parseChaosArgs(process.argv.slice(2));
  const chosen = CHAOS_SCENARIOS.filter((s) => s.name.includes(opts.filter));
  if (!chosen.length) throw new Error(`no scenario has "${opts.filter}" in its name: ${CHAOS_SCENARIOS.map((s) => s.name).join(', ')}`);
  if (!fs.existsSync(opts.exe)) throw new Error(`${opts.exe} is not there`);
  if (await gameIsOn()) {
    console.log('chaos: a League game is running, so not now');
    return 75;
  }
  if (await running()) throw new Error('a session is open already. Run "./x.cmd use stop" first');
  fs.rmSync(OUT, { recursive: true, force: true });

  const from = Date.now();
  const results: ChaosScenarioResult[] = [];
  let unknown: string[] = [];
  try {
    await startSession({ exe: opts.exe, args: ['--mode', 'lcu', '--size', HOME], ms: opts.stay ? 1800000 : 600000, hidden: opts.hidden });
    await icons();
    for (const s of chosen) {
      const r = await run(s, opts.sizes);
      results.push(r);
      if (!opts.json) console.log(r.failure ? formatFailure(r.failure) : `PASS ${r.name} (${r.secs.toFixed(1)} s)`);
      if (r.failure && (opts.stay || !(await running()))) break;
    }
    if (await running()) unknown = (await ask('/opgg-asked')).unknown as string[];
    else if (await gameIsOn()) {
      console.log('chaos: a League game started, so this stopped');
      return 75;
    }
  } finally {
    const s = readSession();
    if (opts.stay && s) console.log('chaos: Locket is still open. "./x.cmd use look --snap now" shows it, "./x.cmd use stop" ends it');
    else if (s) {
      await post(s.port, '/stop', {}, 5000).catch(() => {});
      // The next run may start at once.
      for (let i = 0; i < 50 && fs.existsSync(SESSION); i++) await pause(100);
    }
  }
  const secs = (Date.now() - from) / 1000;
  const good = results.filter((r) => !r.failure).length;
  if (opts.json) console.log(JSON.stringify({ secs, total: chosen.length, passed: good, results, unknown }, null, 2));
  else {
    for (const q of unknown) console.log(`FAIL Locket asks OP.GG something tests/opgg/e2e.json has no answer for: ${q}`);
    console.log(`chaos: ${good}/${chosen.length} passed in ${secs.toFixed(0)} s`);
  }
  return good === chosen.length && !unknown.length ? 0 : 1;
}

const isMain = process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isMain) {
  main().then(
    (code) => process.exit(code),
    (e) => {
      console.error(`chaos: ${(e as Error).message || e}`);
      process.exit(2);
    },
  );
}
