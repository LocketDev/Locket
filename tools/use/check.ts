// Automatic UI, layout, copy, accessibility, and motion invariant checks for Locket.
// Consumes Rune `--tree` / inspect-socket `tree`, `a11y.audit`, `tree.diff`, and `RUNE_MOTION_GATE` output.
import type { A11yAudit, AuditFinding, AuditResult, DiffSummary, MotionAllowEntry, MotionFinding, TreeElement, TreePayload } from '../e2e/types.ts';

const INTERACTIVE = new Set(['button', 'link', 'switch', 'textbox', 'tab', 'checkbox', 'radio', 'menuitem', 'combobox', 'slider']);
const SKIP_CHROME = new Set(['rune-caption-minimize', 'rune-caption-maximize', 'rune-caption-close']);

function area(r: number[]): number {
  return Math.max(0, r[2]!) * Math.max(0, r[3]!);
}

function intersectArea(a: number[], b: number[]): number {
  const x1 = Math.max(a[0]!, b[0]!);
  const y1 = Math.max(a[1]!, b[1]!);
  const x2 = Math.min(a[0]! + a[2]!, b[0]! + b[2]!);
  const y2 = Math.min(a[1]! + a[3]!, b[1]! + b[3]!);
  return x2 > x1 && y2 > y1 ? (x2 - x1) * (y2 - y1) : 0;
}

function isAncestor(aPath: string, bPath: string): boolean {
  return bPath.startsWith(aPath + '/') || aPath.startsWith(bPath + '/');
}

function parentPath(p: string): string | null {
  const i = p.lastIndexOf('/');
  return i > 0 ? p.slice(0, i) : null;
}

function rectsApproxEqual(a: number[], b: number[], tol = 1.5): boolean {
  return (
    Math.abs(a[0]! - b[0]!) <= tol &&
    Math.abs(a[1]! - b[1]!) <= tol &&
    Math.abs(a[2]! - b[2]!) <= tol &&
    Math.abs(a[3]! - b[3]!) <= tol
  );
}

function rectContainsRect(outer: number[], inner: number[], tol = 1.5): boolean {
  return (
    inner[0]! >= outer[0]! - tol &&
    inner[1]! >= outer[1]! - tol &&
    inner[0]! + inner[2]! <= outer[0]! + outer[2]! + tol &&
    inner[1]! + inner[3]! <= outer[1]! + outer[3]! + tol
  );
}

function isOpaqueFill(fill?: string): boolean {
  if (!fill || !fill.startsWith('#')) return false;
  if (fill.length === 7) return true;
  if (fill.length === 9) {
    const alpha = parseInt(fill.slice(7, 9), 16);
    return Number.isFinite(alpha) && alpha >= 0xf0;
  }
  return false;
}

function intersectionRect(a: number[], b: number[]): number[] | null {
  const x1 = Math.max(a[0]!, b[0]!);
  const y1 = Math.max(a[1]!, b[1]!);
  const x2 = Math.min(a[0]! + a[2]!, b[0]! + b[2]!);
  const y2 = Math.min(a[1]! + a[3]!, b[1]! + b[3]!);
  return x2 > x1 && y2 > y1 ? [x1, y1, x2 - x1, y2 - y1] : null;
}

function describe(el: TreeElement): string {
  const id = el.key || el.testId || el.path.split('/').slice(-2).join('/');
  const label = el.label || el.text || '';
  const shown = label ? ` "${label.length > 36 ? label.slice(0, 35) + '…' : label}"` : '';
  return `${id}${shown}`;
}

function fmtRect(r: number[]): string {
  return `[${Math.round(r[0]!)},${Math.round(r[1]!)} ${Math.round(r[2]!)}x${Math.round(r[3]!)}]`;
}

function wordsOf(s: string): string[] {
  return String(s || '').trim().split(/\s+/).filter(Boolean);
}

export interface AuditOptions {
  maxWords?: number;
  checkCopy?: boolean;
  scene?: string;
}

/**
 * Audit a Rune `tree` payload (plus optional `a11y.audit` result).
 * Returns { errors, warnings, stats }.
 */
export function auditTree(tree: TreePayload, a11y: A11yAudit | null, opts: AuditOptions = {}): AuditResult {
  const errors: AuditFinding[] = [];
  const warnings: AuditFinding[] = [];
  const els = Array.isArray(tree?.elements) ? tree.elements : [];
  const [vw, vh] = Array.isArray(tree?.viewport) ? tree.viewport : [0, 0];
  const maxWords = opts.maxWords ?? 150;
  const checkCopy = opts.checkCopy !== false;
  const scene = opts.scene || '';

  // 1. Rune's own warnings: duplicate keys are hard errors; parent overflow warnings are soft
  // warnings because decorative halos and corner badges intentionally extend past their parent.
  for (const w of tree?.warnings || []) {
    const s = String(w);
    if (/^overflow:/i.test(s)) warnings.push({ kind: 'rune-overflow', detail: s });
    else errors.push({ kind: 'rune-warning', detail: s });
  }

  // Index clipping ancestors that stay inside the horizontal viewport so decorative clipped
  // children (sliding gleams, scaled hero posters inside clip_rounded cards) don't false-positive.
  // One as wide as the window, such as the scrolling page, cuts off what the window's edge does.
  const clippedInsideX = els.filter(
    (e) => !e.exiting && e.clips && Array.isArray(e.rect) && e.rect[2]! > 0 && e.rect[2]! < vw! - 3 && e.rect[0]! >= -1.5 && e.rect[0]! + e.rect[2]! <= vw! + 1.5,
  );
  const clippedByAncestor = (path: string) => clippedInsideX.some((c) => path !== c.path && path.startsWith(c.path + '/'));

  const visibleInteractive: TreeElement[] = [];
  let totalWords = 0;
  let clippedTextCount = 0;
  let offscreenCount = 0;
  let placeholderCount = 0;

  for (const e of els) {
    if (e.exiting) continue;
    const op = typeof e.layerOpacity === 'number' ? Math.min(e.opacity ?? 1, e.layerOpacity) : e.opacity ?? 1;
    if (op <= 0.05) continue;
    const r = e.rect;
    if (!Array.isArray(r) || r.length < 4 || r[2]! <= 0.5 || r[3]! <= 0.5) continue;

    const isInteractive = INTERACTIVE.has(e.role || '') || !!e.focusable;
    const inViewY = r[1]! + r[3]! > 0 && r[1]! < vh!;

    // 2. Horizontal overflow / off-viewport controls and unclipped text.
    if (vw! > 0 && inViewY && !SKIP_CHROME.has(e.key || '')) {
      const outX = r[0]! < -1.5 || r[0]! + r[2]! > vw! + 1.5;
      if (outX && !clippedByAncestor(e.path)) {
        if (isInteractive) {
          offscreenCount++;
          errors.push({
            kind: 'offscreen-control',
            key: e.key || e.path,
            detail: `${describe(e)} ${fmtRect(r)} extends outside viewport width ${Math.round(vw!)}`,
          });
        } else if (e.text) {
          offscreenCount++;
          errors.push({
            kind: 'offscreen-text',
            key: e.key || e.path,
            detail: `${describe(e)} ${fmtRect(r)} extends outside viewport width ${Math.round(vw!)}`,
          });
        }
      }
    }

    // 3. Unintended text truncation on interactive controls or short headings/labels.
    if (e.textCut && e.text) {
      clippedTextCount++;
      const short = e.text.length <= 24;
      const item: AuditFinding = {
        kind: 'text-cut',
        key: e.key || e.path,
        detail: `${describe(e)} truncated at ${fmtRect(r)}`,
      };
      if (isInteractive || short) warnings.push(item);
    }

    // 4. Collect visible interactive elements for overlap check.
    if (isInteractive && inViewY && !e.inert && op > 0.25 && !SKIP_CHROME.has(e.key || '')) {
      visibleInteractive.push(e);
    }

    // 5. Copy budget & leaked source names on visible text leaves.
    if (e.text && inViewY && checkCopy) {
      const txt = e.text.trim();
      const ws = wordsOf(txt);
      totalWords += ws.length;
      const isAboutLegal = scene.includes('about') || txt.includes("isn't endorsed by Riot Games") || txt === 'Builds by OP.GG';
      if (!isAboutLegal && /\bOP\.GG\b/i.test(txt)) {
        errors.push({ kind: 'source-name', key: e.key || e.path, detail: `mentions OP.GG in player-facing text: "${txt}"` });
      }
    }

    // 6. Single-letter fallback icon placeholders (bare() renders 1-letter label over unloaded icon).
    if (e.text && e.text.length === 1 && /^[A-Z]$/.test(e.text) && r[2]! >= 24 && r[2]! <= 64 && Math.abs(r[2]! - r[3]!) < 6) {
      placeholderCount++;
    }
  }

  const byPath = new Map<string, TreeElement>();
  const orderByPath = new Map<string, number>();
  for (let i = 0; i < els.length; i++) {
    byPath.set(els[i]!.path, els[i]!);
    orderByPath.set(els[i]!.path, i);
  }

  // An intentional card overlay action (e.g. pencil/bin icons positioned over a card button
  // inside a shared card wrapper whose bounds match the card button).
  const isCardOverlayAction = (card: TreeElement, action: TreeElement, ov: number): boolean => {
    const wrapPath = parentPath(card.path);
    if (!wrapPath || !action.path.startsWith(wrapPath + '/')) return false;
    const wrap = byPath.get(wrapPath);
    if (!wrap?.rect || !card.rect || !action.rect) return false;
    if (!rectsApproxEqual(wrap.rect, card.rect)) return false;
    const aArea = area(action.rect);
    const cArea = area(card.rect);
    return aArea > 0 && aArea < cArea * 0.4 && ov / aArea >= 0.9;
  };

  // True when `top` lives inside an opaque overlay sheet/drawer/modal spanning most of the
  // viewport width painted on top of `under` and covering the overlap rectangle (so `under` is
  // simply behind the sheet, while two colliding opaque sibling cards still fail).
  const isBehindOpaqueSheet = (under: TreeElement, top: TreeElement, ovRect: number[]): boolean => {
    if (vw! <= 0 || (orderByPath.get(top.path) ?? 0) <= (orderByPath.get(under.path) ?? 0)) return false;
    let cur = parentPath(top.path);
    while (cur) {
      if (under.path === cur || under.path.startsWith(cur + '/')) return false;
      const anc = byPath.get(cur);
      if (anc && !anc.exiting && anc.rect && anc.rect[2]! >= vw! * 0.85 && isOpaqueFill(anc.fill)) {
        const op = typeof anc.layerOpacity === 'number' ? Math.min(anc.opacity ?? 1, anc.layerOpacity) : anc.opacity ?? 1;
        if (op >= 0.9 && rectContainsRect(anc.rect, ovRect)) return true;
      }
      cur = parentPath(cur);
    }
    return false;
  };

  // 7. Overlapping interactive controls (siblings / non-ancestors).
  for (let i = 0; i < visibleInteractive.length; i++) {
    const a = visibleInteractive[i]!;
    for (let j = i + 1; j < visibleInteractive.length; j++) {
      const b = visibleInteractive[j]!;
      if (isAncestor(a.path, b.path)) continue;
      const ovRect = intersectionRect(a.rect!, b.rect!);
      if (!ovRect) continue;
      const ov = area(ovRect);
      const small = Math.min(area(a.rect!), area(b.rect!));
      if (small > 0 && ov / small > 0.25) {
        if (isCardOverlayAction(a, b, ov) || isCardOverlayAction(b, a, ov)) continue;
        if (isBehindOpaqueSheet(a, b, ovRect) || isBehindOpaqueSheet(b, a, ovRect)) continue;
        errors.push({
          kind: 'overlap-control',
          detail: `${describe(a)} ${fmtRect(a.rect!)} overlaps ${describe(b)} ${fmtRect(b.rect!)} (${Math.round((100 * ov) / small)}%)`,
        });
      }
    }
  }

  // 8. Tooltip bounds check.
  if (tree?.tooltip?.rect && vw! > 0 && vh! > 0) {
    const tr = tree.tooltip.rect;
    if (tr[0]! < -1 || tr[1]! < -1 || tr[0]! + tr[2]! > vw! + 1 || tr[1]! + tr[3]! > vh! + 1) {
      errors.push({
        kind: 'tooltip-offscreen',
        detail: `tooltip "${String(tree.tooltip.text || '').slice(0, 40)}" ${fmtRect(tr)} outside ${Math.round(vw!)}x${Math.round(vh!)}`,
      });
    }
  }

  // 9. Soft copy density warning.
  if (checkCopy && totalWords > maxWords && !scene.includes('about')) {
    warnings.push({ kind: 'word-budget', detail: `${totalWords} visible words (guideline ~125, warn >${maxWords})` });
  }

  // 10. Missing icon placeholder notice.
  if (placeholderCount > 0) {
    warnings.push({ kind: 'missing-icon', detail: `${placeholderCount} icon(s) fell back to single-letter placeholder` });
  }

  // 11. Rune a11y.audit issues (contrast, labels, target sizes).
  let a11yCount = 0;
  for (const issue of a11y?.issues || []) {
    a11yCount++;
    warnings.push({
      kind: `a11y:${issue.rule}`,
      key: issue.key,
      detail: `${issue.key || issue.role || 'node'}: ${issue.detail || issue.rule}`,
    });
  }

  return {
    errors,
    warnings,
    stats: {
      elements: els.length,
      interactive: visibleInteractive.length,
      words: totalWords,
      clipped: clippedTextCount,
      offscreen: offscreenCount,
      placeholders: placeholderCount,
      a11y: a11yCount,
    },
  };
}

/**
 * Parse RUNE_MOTION_GATE text report and split against allowlist patterns.
 * Allowlist entries: { kind, pathIncludes, scene?, reason }.
 */
export function filterMotionFindings(reportText: string, allowlist: MotionAllowEntry[] = [], scene = ''): { unexpected: MotionFinding[]; allowed: (MotionFinding & { reason: string })[] } {
  const unexpected: MotionFinding[] = [];
  const allowed: (MotionFinding & { reason: string })[] = [];
  for (const raw of String(reportText || '').split(/\r?\n/)) {
    const line = raw.trim();
    if (!line || line.startsWith('#')) continue;
    const m = line.match(/^([a-z0-9-]+)\s+(.+?)\s+@(\d+)\s+(.*)$/);
    if (!m) continue;
    const finding: MotionFinding = { kind: m[1]!, path: m[2]!, frame: Number(m[3]), detail: m[4]!, raw: line };
    const hit = allowlist.find(
      (a) => (!a.kind || a.kind === finding.kind) && (!a.scene || a.scene === scene) && (!a.pathIncludes || finding.path.includes(a.pathIncludes)),
    );
    if (hit) allowed.push({ ...finding, reason: hit.reason || 'allowed' });
    else unexpected.push(finding);
  }
  return { unexpected, allowed };
}

/**
 * Summarize a `tree.diff` response from Rune's inspect socket.
 */
export function summarizeDiff(diff: { added?: unknown[]; updated?: unknown[]; removed?: unknown[]; full?: boolean; nodes?: unknown[]; revision?: number } | null): DiffSummary {
  if (!diff) return { changed: false, text: 'no diff' };
  const added = (diff.added || []).length;
  const updated = (diff.updated || []).length;
  const removed = (diff.removed || []).length;
  const full = !!diff.full;
  const changed = full || added > 0 || updated > 0 || removed > 0;
  const text = full ? `full snapshot (${(diff.nodes || []).length} nodes, rev ${diff.revision})` : `+${added} ~${updated} -${removed} (rev ${diff.revision})`;
  return { changed, added, updated, removed, full, revision: diff.revision, text };
}

export function formatAudit(res: AuditResult, label = ''): string {
  const head = label ? `[${label}] ` : '';
  const s = res.stats;
  const lines = [`${head}${res.errors.length} error(s), ${res.warnings.length} warning(s) — ${s.elements} els, ${s.interactive} controls, ${s.words} words`];
  for (const e of res.errors) lines.push(`  ERR  [${e.kind}] ${e.detail}`);
  for (const w of res.warnings) lines.push(`  WARN [${w.kind}] ${w.detail}`);
  return lines.join('\n');
}
