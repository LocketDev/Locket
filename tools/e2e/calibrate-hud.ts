// HUD calibration from real League: discover, tag and capture background PNGs taken from a real League game
// (Practice Tool, Custom, or a real match) at various resolutions and GlobalScale settings, so game.ts can check
// Locket's marks against what League really draws.
//   node tools/e2e/calibrate-hud.ts list                      what profiles are saved under seed/hud/
//   node tools/e2e/calibrate-hud.ts matrix                    coverage vs the standard scenes and scales
//   node tools/e2e/calibrate-hud.ts config                    what the real League Config says (read-only)
//   node tools/e2e/calibrate-hud.ts tag <scene> <image.png>   file a capture under seed/hud/<profile>/<scene>.png
//   node tools/e2e/calibrate-hud.ts capture <scene>           grab the visible RiotWindowClass window and tag it
// Profiles live in <seed>/hud/<width>x<height>@<scale.toFixed(4)>[-mirrored]/ with meta.json and one PNG per scene.
import fs from 'node:fs';
import path from 'node:path';
import os from 'node:os';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { leagueDir, parseGameCfg, readLeagueConfig, resolveSeedDir } from './league.ts';
import type { GameConfig, HudMeta, HudProfile, PngSize } from './types.ts';

const HERE = path.dirname(fileURLToPath(import.meta.url));

export const SCENES = ['loading', 'playing', 'tab', 'late', 'late-tab'];
export const DEFAULT_SCALES = [0.0, 0.5, 0.6732, 1.0];

export { leagueDir, parseGameCfg, readLeagueConfig };

// PNG IHDR: 8-byte magic, then the first chunk's length (13), "IHDR", width and height as big-endian uint32.
export function readPngSize(filePathOrBuffer: string | Buffer): PngSize {
  const buf = Buffer.isBuffer(filePathOrBuffer) ? filePathOrBuffer : fs.readFileSync(filePathOrBuffer);
  const magic = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
  if (buf.length < 24 || !magic.every((b, i) => buf[i] === b)) throw new Error('not a valid PNG (bad magic)');
  if (buf.toString('ascii', 12, 16) !== 'IHDR') throw new Error('not a valid PNG (first chunk is not IHDR)');
  return { width: buf.readUInt32BE(16), height: buf.readUInt32BE(20) };
}

// The canonical profile directory name: 1920x1080@0.6732, or 1920x1080@0.6732-mirrored.
export function profileId(width: number, height: number, globalScale: number, mirrored = false): string {
  return `${width}x${height}@${Number(globalScale).toFixed(4)}${mirrored ? '-mirrored' : ''}`;
}

// Accepts the canonical form and manually-typed ones like 1920x1080@0.5 or 1920x1080@1.
export function parseProfileName(name: string): { width: number; height: number; globalScale: number; mirrored: boolean } | null {
  const m = /^(\d+)x(\d+)@([\d.]+)(-mirrored)?$/.exec(name);
  if (!m) return null;
  const width = +m[1]!;
  const height = +m[2]!;
  const globalScale = +m[3]!;
  if (!width || !height || !Number.isFinite(globalScale)) return null;
  return { width, height, globalScale, mirrored: !!m[4] };
}

// Scans <seedDir>/hud for profile directories that hold at least one valid scene PNG.
export function discoverProfiles(seedDir: string): HudProfile[] {
  const hud = path.join(seedDir, 'hud');
  let entries: fs.Dirent[] = [];
  try {
    entries = fs.readdirSync(hud, { withFileTypes: true });
  } catch {
    return [];
  }
  const out: HudProfile[] = [];
  for (const e of entries) {
    if (!e.isDirectory()) continue;
    const dir = path.join(hud, e.name);
    let info = parseProfileName(e.name);
    // A meta.json can fill in or override what the folder name says.
    let meta: HudMeta | null = null;
    try {
      meta = JSON.parse(fs.readFileSync(path.join(dir, 'meta.json'), 'utf8'));
    } catch {}
    if (meta) info = { width: meta.width, height: meta.height, globalScale: meta.globalScale, mirrored: !!meta.mirroredScoreboard };
    if (!info || !info.width || !info.height) continue;
    const scenes: Record<string, string> = {};
    for (const s of SCENES) {
      const f = path.join(dir, s + '.png');
      try {
        readPngSize(f);
        scenes[s] = f;
      } catch {}
    }
    if (!Object.keys(scenes).length) continue;
    out.push({ id: profileId(info.width, info.height, info.globalScale, info.mirrored), dir, ...info, scenes, meta });
  }
  return out.sort((a, b) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0));
}

export interface TagOptions {
  src: string;
  scene: string;
  seedDir: string;
  leagueDir?: string | null;
  width?: number;
  height?: number;
  globalScale?: number;
  mirrored?: boolean;
  source?: string;
}

// Copies a captured PNG into <seedDir>/hud/<id>/<scene>.png and writes meta.json beside it. Width and height come from
// the PNG itself when omitted; globalScale, windowMode and mirroredScoreboard come from the real League Config when omitted.
export function tagBackground(opts: TagOptions): { id: string; file: string; meta: HudMeta } {
  const { src, scene, seedDir } = opts;
  if (!SCENES.includes(scene)) throw new Error(`unknown scene '${scene}'; want one of ${SCENES.join(', ')}`);
  const size = readPngSize(src);
  const width = opts.width || size.width;
  const height = opts.height || size.height;
  // Read the real League Config once, only for the fields the caller omitted.
  let cfg: GameConfig | null = null;
  const league = () => cfg ?? (cfg = readLeagueConfig(opts.leagueDir || leagueDir()));
  const globalScale = opts.globalScale === undefined ? league().globalScale : opts.globalScale;
  const mirrored = opts.mirrored === undefined ? league().mirroredScoreboard : opts.mirrored;
  const id = profileId(width, height, globalScale, mirrored);
  const dir = path.join(seedDir, 'hud', id);
  fs.mkdirSync(dir, { recursive: true });
  const file = path.join(dir, scene + '.png');
  fs.copyFileSync(src, file);
  const metaPath = path.join(dir, 'meta.json');
  let meta: Partial<HudMeta> = {};
  try {
    meta = JSON.parse(fs.readFileSync(metaPath, 'utf8'));
  } catch {}
  let windowMode = meta.windowMode;
  if (windowMode === undefined) {
    try {
      windowMode = league().windowMode;
    } catch {}
  }
  const full: HudMeta = {
    width,
    height,
    globalScale,
    windowMode,
    mirroredScoreboard: mirrored,
    source: opts.source || meta.source || 'game',
    updatedAt: new Date().toISOString(),
  };
  fs.writeFileSync(metaPath, JSON.stringify(full, null, 2));
  return { id, file, meta: full };
}

// A short summary of what is saved and what the standard matrix still needs.
export function matrixReport(seedDir: string): string {
  const profiles = discoverProfiles(seedDir);
  const lines: string[] = [];
  lines.push(`${profiles.length} profile(s) under ${path.join(seedDir, 'hud')}`);
  for (const p of profiles) {
    const have = SCENES.filter((s) => p.scenes[s]);
    const missing = SCENES.filter((s) => !p.scenes[s]);
    lines.push(`  ${p.id}  scenes: ${have.length ? have.join(', ') : '(none)'}${missing.length ? `  missing: ${missing.join(', ')}` : ''}`);
  }
  const scales = [...new Set(profiles.map((p) => p.globalScale))].sort((a, b) => a - b);
  const wanted = DEFAULT_SCALES.filter((s) => !scales.some((g) => Math.abs(g - s) < 0.0001));
  lines.push(`scales present: ${scales.length ? scales.join(', ') : '(none)'}`);
  if (wanted.length) lines.push(`recommended scales not yet captured: ${wanted.join(', ')}`);
  return lines.join('\n');
}

// ---------------------------------------------------------------------------
// CLI. Only runs when this file is the entry point; the config command is strictly read-only.
// ---------------------------------------------------------------------------
const isMain = process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isMain) {
  const args = process.argv.slice(2);
  const opt = (name: string, def: string | null): string | null => {
    const i = args.indexOf('--' + name);
    return i >= 0 && i + 1 < args.length ? args[i + 1]! : def;
  };
  const flag = (name: string) => args.includes('--' + name);

  const seedDir = path.resolve(opt('seed', resolveSeedDir(HERE))!);
  const cmd = args[0];

  if (cmd === 'list') {
    const profiles = discoverProfiles(seedDir);
    if (!profiles.length) {
      console.log(`no profiles under ${path.join(seedDir, 'hud')}`);
      process.exit(0);
    }
    for (const p of profiles) console.log(`${p.id}  ${Object.keys(p.scenes).join(', ')}`);
  } else if (cmd === 'matrix') {
    console.log(matrixReport(seedDir));
  } else if (cmd === 'config') {
    const dir = opt('league-dir', leagueDir())!;
    const cfg = readLeagueConfig(dir);
    console.log(`League dir: ${dir}`);
    console.log(`  Width:              ${cfg.width ?? '(not set)'}`);
    console.log(`  Height:             ${cfg.height ?? '(not set)'}`);
    console.log(`  WindowMode:         ${cfg.windowMode ?? '(not set)'}`);
    console.log(`  GlobalScale:        ${cfg.globalScale}`);
    console.log(`  MirroredScoreboard: ${cfg.mirroredScoreboard}`);
  } else if (cmd === 'tag') {
    const scene = args[1];
    const image = args[2];
    if (!scene || !image) {
      console.error('usage: tag <scene> <image.png> [--scale <0..1>] [--size <WxH>] [--mirrored] [--source <label>] [--league-dir <dir>] [--seed <dir>]');
      process.exit(1);
    }
    const sizeOpt = opt('size', null);
    const [w, h] = sizeOpt ? sizeOpt.split('x').map(Number) : [undefined, undefined];
    const scaleOpt = opt('scale', null);
    const result = tagBackground({
      src: path.resolve(image),
      scene,
      seedDir,
      leagueDir: opt('league-dir', null),
      width: w,
      height: h,
      globalScale: scaleOpt !== null ? +scaleOpt : undefined,
      mirrored: flag('mirrored') ? true : undefined,
      source: opt('source', 'game')!,
    });
    console.log(`tagged ${scene} as ${result.id}\n  ${result.file}`);
  } else if (cmd === 'capture') {
    const scene = args[1];
    if (!scene || !SCENES.includes(scene)) {
      console.error(`usage: capture <scene> (one of ${SCENES.join(', ')}) [--scale <0..1>] [--mirrored] [--delay <ms>] [--league-dir <dir>] [--seed <dir>]`);
      process.exit(1);
    }
    const delay = Math.max(0, Math.floor(+(opt('delay', '300') || '0') || 0));
    const scaleOpt = opt('scale', null);
    const tmp = path.join(os.tmpdir(), `locket-calibrate-${process.pid}.png`);
    // A small PowerShell helper: wait `delay` ms (e.g. so Tab can be held), find the visible RiotWindowClass window
    // in physical pixels (DPI-aware), and print it to a PNG. Nothing is written to game.cfg.
    const ps = `
if (${delay} -gt 0) { Start-Sleep -Milliseconds ${delay} }
Add-Type -AssemblyName System.Drawing
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System; using System.Drawing; using System.Drawing.Imaging; using System.Runtime.InteropServices; using System.Text;
public class Cap {
  delegate bool Each(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool SetProcessDpiAwarenessContext(IntPtr c);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder b, int n);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out Box b);
  [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each e, IntPtr l);
  struct Box { public int l, t, r, b; }
  public static void Save(string file) {
    SetProcessDpiAwarenessContext((IntPtr)(-4));
    IntPtr found = IntPtr.Zero;
    EnumWindows((h, l) => { var b = new StringBuilder(256); GetClassNameW(h, b, 256);
      if (b.ToString() == "RiotWindowClass" && IsWindowVisible(h)) { found = h; return false; } return true; }, IntPtr.Zero);
    if (found == IntPtr.Zero) throw new Exception("no visible RiotWindowClass window (is a League game open?)");
    Box r; GetWindowRect(found, out r); int w = r.r - r.l, h = r.b - r.t;
    using (var bmp = new Bitmap(w, h, PixelFormat.Format32bppPArgb))
    using (var g = Graphics.FromImage(bmp)) {
      var dc = g.GetHdc(); PrintWindow(found, dc, 2); g.ReleaseHdc(dc);
      bmp.Save(file, ImageFormat.Png);
    }
  }
}
'@
[Cap]::Save('${tmp.replace(/'/g, "''")}')
`;
    try {
      execFileSync('powershell', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-Command', ps], { stdio: ['ignore', 'inherit', 'inherit'] });
    } catch (e) {
      console.error('capture failed:', (e as Error).message);
      process.exit(1);
    }
    const result = tagBackground({
      src: tmp,
      scene,
      seedDir,
      leagueDir: opt('league-dir', null),
      globalScale: scaleOpt !== null ? +scaleOpt : undefined,
      mirrored: flag('mirrored') ? true : undefined,
      source: 'game',
    });
    fs.rmSync(tmp, { force: true });
    console.log(`captured ${scene} as ${result.id}\n  ${result.file}`);
  } else {
    console.error(`unknown command '${cmd ?? ''}'\nusage: node tools/e2e/calibrate-hud.ts <list|matrix|config|tag|capture> …`);
    process.exit(1);
  }
}
