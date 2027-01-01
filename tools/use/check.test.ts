import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { auditTree, filterMotionFindings, summarizeDiff } from './check.ts';
import { buildPointerEvent, normalizeKeyName, prepareOutputPath, viewToWindowScale } from './daemon.ts';

const HERE = path.dirname(fileURLToPath(import.meta.url));

test('catches offscreen button like the home See all bug', () => {
  const tree = {
    viewport: [960, 1000],
    warnings: [],
    elements: [{ path: 'root/body/row/past', key: 'past', role: 'button', label: 'See all', focusable: true, opacity: 1, rect: [942, 680, 62, 26] }],
  };
  const res = auditTree(tree, null);
  assert.equal(res.errors.length, 1);
  assert.equal(res.errors[0]!.kind, 'offscreen-control');
  assert.match(res.errors[0]!.detail, /See all/);
});

test('catches text past the edge of a page that clips, as wide as the window', () => {
  const tree = {
    viewport: [800, 833],
    warnings: [],
    elements: [
      { path: 'root/body', clips: true, opacity: 1, rect: [0, 0, 800, 833] },
      { path: 'root/body/note/words', role: 'text', text: 'All your rune pages are in use', opacity: 1, rect: [62, 281, 1102, 17.5] },
    ],
  };
  assert.deepEqual(auditTree(tree, null).errors.map((e) => e.kind), ['offscreen-text']);
});

test('ignores decorative elements clipped inside a clipping ancestor', () => {
  const tree = {
    viewport: [960, 1000],
    warnings: [],
    elements: [
      { path: 'root/card', key: 'find', role: 'button', focusable: true, clips: true, opacity: 1, rect: [280, 6, 360, 36] },
      { path: 'root/card/gleam-0', key: 'gleam-0', role: 'generic', opacity: 1, rect: [620, 6, 80, 36] },
    ],
  };
  const res = auditTree(tree, null);
  assert.equal(res.errors.length, 0);
});

test('catches overlapping interactive siblings, source name leak, and rune warnings', () => {
  const tree = {
    viewport: [960, 1000],
    warnings: ['duplicate key "foo"', 'overflow: decorative/halo 24.0pt past its parent'],
    elements: [
      { path: 'root/a', key: 'a', role: 'button', label: 'Play', focusable: true, opacity: 1, rect: [10, 10, 100, 30] },
      { path: 'root/b', key: 'b', role: 'button', label: 'Stop', focusable: true, opacity: 1, rect: [20, 12, 100, 30] },
      { path: 'root/msg', role: 'text', text: 'OP.GG failed to load', opacity: 1, rect: [10, 60, 200, 20] },
    ],
  };
  const res = auditTree(tree, null);
  const kinds = res.errors.map((e) => e.kind);
  assert.ok(kinds.includes('rune-warning'));
  assert.ok(kinds.includes('overlap-control'));
  assert.ok(kinds.includes('source-name'));
  assert.ok(res.warnings.some((w) => w.kind === 'rune-overflow'));
});

test('catches offscreen tooltips and warns on truncated button labels', () => {
  const tree = {
    viewport: [640, 720],
    warnings: [],
    tooltip: { text: 'Long tooltip', rect: [500, 10, 200, 40] },
    elements: [{ path: 'root/btn', key: 'btn', role: 'button', text: 'Settings', textCut: true, focusable: true, opacity: 1, rect: [10, 10, 40, 24] }],
  };
  const res = auditTree(tree, null);
  assert.equal(res.errors.length, 1);
  assert.equal(res.errors[0]!.kind, 'tooltip-offscreen');
  assert.equal(res.warnings.some((w) => w.kind === 'text-cut'), true);
});

test('filters RUNE_MOTION_GATE findings against allowlist', () => {
  const report = ['pop-in           rune-frame/#0/#2    @1    mounted at opacity 1.00', 'ink-overlap      rune-frame/#0/a     @18   overlaps b by 100%'].join('\n');
  const out = filterMotionFindings(report, [{ kind: 'pop-in', pathIncludes: 'rune-frame/#0/#2', reason: 'scroll edge fade' }], 'ready');
  assert.equal(out.allowed.length, 1);
  assert.equal(out.unexpected.length, 1);
  assert.equal(out.unexpected[0]!.kind, 'ink-overlap');
});

test('summarizes tree.diff cleanly', () => {
  assert.equal(summarizeDiff({ added: [{}], updated: [], removed: [], revision: 4 }).changed, true);
  assert.equal(summarizeDiff({ added: [], updated: [], removed: [], revision: 4 }).changed, false);
});

test('allows card overlay actions like own + pencil/bin while still catching real overlaps', () => {
  const tree = {
    viewport: [640, 720],
    warnings: [],
    elements: [
      { path: 'root/card', role: 'generic', opacity: 1, rect: [478, 341, 146, 48] },
      { path: 'root/card/own', key: 'own', role: 'button', label: 'Zed killer', focusable: true, opacity: 1, rect: [478, 341, 146, 48] },
      { path: 'root/card/#1', role: 'generic', opacity: 1, rect: [595, 343, 24, 44] },
      { path: 'root/card/#1/pencil', key: 'pencil', role: 'button', label: 'Change your runes', focusable: true, opacity: 1, rect: [595, 343, 24, 22] },
      { path: 'root/card/#1/bin', key: 'bin', role: 'button', label: 'Delete yours', focusable: true, opacity: 1, rect: [595, 365, 24, 22] },
    ],
  };
  assert.equal(auditTree(tree, null).errors.length, 0);

  // Overlapping action icons inside the card still fail.
  const broken = {
    ...tree,
    elements: [
      ...tree.elements.slice(0, 4),
      { path: 'root/card/#1/bin', key: 'bin', role: 'button', label: 'Delete yours', focusable: true, opacity: 1, rect: [595, 345, 24, 22] },
    ],
  };
  assert.equal(auditTree(broken, null).errors.some((e) => e.kind === 'overlap-control'), true);
});

test('allows opaque bottom drawer over scrolled page while catching transparent cross-screen overlap', () => {
  const withDrawer = {
    viewport: [640, 720],
    warnings: [],
    elements: [
      { path: 'root/body/mine-127', key: 'mine-127', role: 'button', label: 'Lissandra', focusable: true, opacity: 1, rect: [16, 596, 297, 62] },
      { path: 'root/sheet', key: 'm-draft-drawer', role: 'generic', opacity: 1, fill: '#101214ff', rect: [0, 624, 640, 96] },
      { path: 'root/sheet/drawer', key: 'drawer', role: 'button', label: 'Everyone else', focusable: true, opacity: 1, rect: [0, 624, 640, 32] },
    ],
  };
  assert.equal(auditTree(withDrawer, null).errors.length, 0);

  // Transparent layer (like Home/Settings crossfade) still catches overlapping controls.
  const transparent = {
    viewport: [640, 720],
    warnings: [],
    elements: [
      { path: 'root/home/play', key: 'play', role: 'button', label: 'Play', focusable: true, opacity: 1, rect: [20, 100, 120, 36] },
      { path: 'root/settings', role: 'generic', opacity: 1, fill: '#00000000', rect: [0, 0, 640, 720] },
      { path: 'root/settings/close', key: 'close', role: 'button', label: 'Close', focusable: true, opacity: 1, rect: [30, 105, 120, 36] },
    ],
  };
  assert.equal(auditTree(transparent, null).errors.some((e) => e.kind === 'overlap-control'), true);

  // Two overlapping opaque sibling cards (not full-width overlay sheets) must still report overlap-control.
  const opaqueCards = {
    viewport: [640, 720],
    warnings: [],
    elements: [
      { path: 'root/card-a', role: 'generic', opacity: 1, fill: '#1b1d21ff', rect: [16, 100, 290, 80] },
      { path: 'root/card-a/btn-a', key: 'btn-a', role: 'button', label: 'Card A', focusable: true, opacity: 1, rect: [24, 110, 200, 40] },
      { path: 'root/card-b', role: 'generic', opacity: 1, fill: '#1b1d21ff', rect: [40, 108, 290, 80] },
      { path: 'root/card-b/btn-b', key: 'btn-b', role: 'button', label: 'Card B', focusable: true, opacity: 1, rect: [48, 118, 200, 40] },
    ],
  };
  assert.equal(auditTree(opaqueCards, null).errors.some((e) => e.kind === 'overlap-control'), true);
});

test('filterMotionFindings parses paths containing spaces and keeps ink-overlap caught', () => {
  const allow = JSON.parse(fs.readFileSync(path.join(HERE, 'motion-allow.json'), 'utf8'));
  const report = [
    'fade-snap        runes/#2/#0/rune Rune(8112)   @14   opacity 0.30 → 1.00 in one frame',
    'jump             runes/#2/#0/rune Rune(8112)   @14   x 44.1 → 34.2 (-9.9 pt) in one frame',
    'ink-overlap      body-0-Home/#2/a              @18   overlaps body-0-Settings/#2/In game/#1 by 77%',
  ].join('\n');
  const lock = filterMotionFindings(report, allow, 'locking-play');
  assert.equal(lock.allowed.length, 2);
  assert.equal(lock.unexpected.length, 1);
  assert.equal(lock.unexpected[0]!.kind, 'ink-overlap');
  assert.equal(lock.allowed[0]!.path, 'runes/#2/#0/rune Rune(8112)');
});

test('normalizeKeyName maps Enter/Return/Backspace/Space to Rune key names', () => {
  assert.equal(normalizeKeyName('Enter'), 'Enter');
  assert.equal(normalizeKeyName('enter'), 'Enter');
  assert.equal(normalizeKeyName('Return'), 'Enter');
  assert.equal(normalizeKeyName('return'), 'Enter');
  assert.equal(normalizeKeyName('Backspace'), 'Backspace');
  assert.equal(normalizeKeyName('BackSpace'), 'Backspace');
  assert.equal(normalizeKeyName('bs'), 'Backspace');
  assert.equal(normalizeKeyName('Space'), ' ');
  assert.equal(normalizeKeyName('esc'), 'Escape');
  assert.equal(normalizeKeyName('1'), '1');
});

test('viewToWindowScale and buildPointerEvent handle DPI scaling and UI zoom accurately', () => {
  // 100% OS DPI, 960x1000 window, 1.2x UI zoom -> viewport is 800x833.33, scale is 1.2
  assert.equal(Math.round(viewToWindowScale({ viewport: [800, 833.33], scale: 1.2 }, [960, 1000]) * 100), 120);
  // 120% OS DPI, 960x1000 window, 1.2x UI zoom -> viewport is still 800x833.33, scale is 1.44
  assert.equal(Math.round(viewToWindowScale({ viewport: [800, 833.33], scale: 1.44 }, [960, 1000]) * 100), 120);
  // 150% OS DPI, 640x720 window, 1.0x UI zoom -> viewport is 640x720, scale is 1.5
  assert.equal(Math.round(viewToWindowScale({ viewport: [640, 720], scale: 1.5 }, [640, 720]) * 100), 100);
  // Height-clamped window (960x688) at 150% OS DPI -> zoom is 1.0
  assert.equal(Math.round(viewToWindowScale({ viewport: [960, 688], scale: 1.5 }, [960, 1000]) * 100), 100);

  // Element clicks prefer key=path (no zoom/DPI math needed); right-click uses 'secondary'
  const byElem = buildPointerEvent('click', { matched: { path: 'root/bar/settings', key: 'settings', rect: [740, 10, 32, 32] }, right: true }, 1.2);
  assert.deepEqual(byElem, { t: 0, type: 'click', key: 'root/bar/settings', button: 'secondary' });

  // Coordinate clicks scale view points by zoom into window points
  const byCoord = buildPointerEvent('click', { x: 100, y: 200 }, 1.2);
  assert.deepEqual(byCoord, { t: 0, type: 'click', x: 120, y: 240 });
});

test('prepareOutputPath removes pre-existing file so reusing a picture name succeeds', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'locket-use-test-'));
  try {
    const first = prepareOutputPath(dir, 'shot1', '.png');
    assert.equal(first, path.join(dir, 'shot1.png'));
    fs.writeFileSync(first, 'old-png');
    assert.equal(fs.existsSync(first), true);

    const second = prepareOutputPath(dir, 'shot1', '.png');
    assert.equal(second, first);
    assert.equal(fs.existsSync(second), false, 'existing file removed before Rune snap writes');

    const withExt = prepareOutputPath(dir, '../weird name.png', '.png');
    assert.equal(path.dirname(withExt), dir);
    assert.ok(withExt.endsWith('.png'));
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});
