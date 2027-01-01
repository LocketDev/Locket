// Offline tests for chaos-sweep: no Locket, no League.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { CHAOS_SCENARIOS } from './chaos-scenarios.ts';
import { describeStep, formatFailure, parseChaosArgs, treeHas, treeHasLoadingCards, visibleTexts } from './chaos-sweep.ts';
import { isLeagueGameRunning, seedSavedBuilds, validateSavedMode } from './daemon.ts';
import { ROOT } from './session.ts';
import type { TreeElement } from '../e2e/types.ts';

const ANSWERS = path.join(ROOT, 'tests', 'opgg', 'e2e.json');
const el = (o: Partial<TreeElement>): TreeElement => ({ path: 'root/x', rect: [0, 0, 100, 20], ...o });

function home() {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'chaos-home-'));
  const names = { Aatrox: '266', Ahri: '103', Ashe: '22', Garen: '86', Kaisa: '145', Lissandra: '127' };
  fs.mkdirSync(path.join(dir, '16.24.1'));
  fs.writeFileSync(path.join(dir, '16.24.1', 'champion.json'), JSON.stringify({ data: Object.fromEntries(Object.entries(names).map(([k, key]) => [k, { key }])) }));
  fs.writeFileSync(path.join(dir, 'patch.txt'), '16.24.1');
  fs.mkdirSync(path.join(dir, 'icons'));
  fs.writeFileSync(path.join(dir, 'icons', 'a.png'), 'x');
  fs.writeFileSync(path.join(dir, 'chosen.json'), '{}');
  fs.mkdirSync(path.join(dir, 'builds'));
  fs.writeFileSync(path.join(dir, 'builds', 'vs-1-top.txt'), 'x');
  return dir;
}

test('only the three kinds of saved builds are taken', () => {
  for (const m of ['none', 'fresh', 'old']) assert.equal(validateSavedMode(m), m);
  for (const m of ['', 'New', undefined, null, 3]) assert.throws(() => validateSavedMode(m), /none, fresh or old/);
});

test('saved builds look as Locket wrote them, and nothing else of the player stays', () => {
  const dir = home();
  try {
    const now = 1_800_000_000;
    for (const [mode, age] of [['fresh', 0], ['old', 3 * 86400]] as const) {
      const names = seedSavedBuilds(dir, mode, ANSWERS, now);
      assert.deepEqual(fs.readdirSync(path.join(dir, 'builds')).sort(), [...names].sort());
      for (const n of ['ranked-266-top-emerald_plus.txt', 'ranked-145-top-emerald_plus.txt', 'ranked-145-adc-emerald_plus.txt', 'aram-22-mid-emerald_plus.txt']) assert.ok(names.includes(n), n);
      assert.ok(!names.includes('ranked-86-mid-emerald_plus.txt'), 'the answer to which lane it plays is no build');
      const [head, ...text] = fs.readFileSync(path.join(dir, 'builds', 'ranked-266-top-emerald_plus.txt'), 'utf8').split('\n');
      assert.equal(head, `${now - age} 16.24.1`);
      assert.match(text.join('\n'), /LolGetChampionAnalysis\("AATROX","TOP"/);
    }
    assert.deepEqual(seedSavedBuilds(dir, 'none', ANSWERS), []);
    assert.deepEqual(fs.readdirSync(dir).sort(), ['16.24.1', 'icons', 'patch.txt']);
    assert.ok(fs.existsSync(path.join(dir, 'icons', 'a.png')));
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('a game is told from the client and from nothing', () => {
  assert.ok(isLeagueGameRunning('"League of Legends.exe","4120","Console","1","2,104,332 K"\r\n'));
  assert.ok(!isLeagueGameRunning('"LeagueClient.exe","4120","Console","1","204,332 K"\r\n'));
  assert.ok(!isLeagueGameRunning('INFO: No tasks are running which match the specified criteria.\r\n'));
  assert.ok(!isLeagueGameRunning(''));
});

test('only what can be seen counts as seen', () => {
  const tree = {
    elements: [
      el({ text: 'Eclipse' }),
      el({ label: 'Runes, items and spells imported' }),
      el({ text: 'Leaving', exiting: true }),
      el({ text: 'Faded', opacity: 0 }),
      el({ text: 'Under a faded one', layerOpacity: 0.01 }),
      el({ text: 'Flat', rect: [0, 0, 50, 0] }),
      el({ text: 'Eclipse' }),
    ],
  };
  assert.deepEqual(visibleTexts(tree), ['Eclipse', 'Runes, items and spells imported']);
  assert.ok(treeHas(tree, 'items and'));
  assert.ok(!treeHas(tree, 'Leaving'));
});

test('empty cards are those of a build on its way', () => {
  const card = el({ fill: '#1c1c22ff', rect: [0, 0, 430, 230] });
  assert.ok(treeHasLoadingCards({ elements: [card, card] }));
  assert.ok(!treeHasLoadingCards({ elements: [card] }));
  assert.ok(!treeHasLoadingCards({ elements: [card, card, el({ text: 'Buy in order' })] }));
  assert.ok(!treeHasLoadingCards({ elements: [card, { ...card, label: 'Conqueror' }] }));
});

test('options are checked', () => {
  const o = parseChaosArgs(['--filter', 'opgg', '--stay', '--sizes', '640x720', '--no-hidden']);
  assert.deepEqual([o.filter, o.stay, o.sizes, o.hidden, o.json], ['opgg', true, ['640x720'], false, false]);
  for (const bad of [['--filter'], ['--sizes', 'big'], ['--fliter', 'x'], ['--exe', '--stay']]) assert.throws(() => parseChaosArgs(bad));
});

test('a failure says where, what was there and how to see it', () => {
  const said = formatFailure({ scenario: 'opgg-slow', step: 4, what: describeStep({ see: 'Aatrox' }), found: 'League is closed', picture: 'a.png' });
  for (const s of ['opgg-slow, step 4', 'see "Aatrox"', 'found: League is closed', 'a.png', '--filter opgg-slow --stay']) assert.ok(said.includes(s), s);
});

test('every scenario is a moment of a player, and is looked at', () => {
  assert.equal(new Set(CHAOS_SCENARIOS.map((s) => s.name)).size, CHAOS_SCENARIOS.length);
  for (const s of CHAOS_SCENARIOS) {
    assert.match(s.name, /^[a-z-]+$/);
    assert.ok(s.moment.length > 30, `${s.name} says when it happens`);
    validateSavedMode(s.saved);
    const looks = s.steps.filter((x) => 'look' in x).map((x) => x.look);
    assert.ok(looks.length && new Set(looks).size === looks.length, `${s.name} is looked at, each time under another name`);
    for (const x of s.steps) assert.ok(describeStep(x));
  }
});
