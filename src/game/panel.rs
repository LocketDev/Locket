//! The in-game panel (F16): a small click-through window over League, drawn by GDI+ without the
//! GPU or Rune. It never takes focus, never takes a click, never plays a sound and never hooks.
//! The tray process shows it; drawing and layout are pure enough to test without League.

use crate::cards::{Act, Cue, Scene};
use crate::scene::{self, Mark};
use crate::live::{Frame, Later, Next, Show, Strong};
use crate::power;
use std::collections::HashMap;
use std::ffi::c_void;
#[cfg(test)]
use std::path::Path;

// ---------------------------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------------------------

/// An image the panel asks for; the caller hands back PNG bytes, or `None` while it has none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    Champion(i64),
    Item(i64),
    Ability(i64, char),
}

/// Premultiplied BGRA pixels, top row first.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<u32>,
}

pub struct Game {
    /// Client area on screen: left, top, right, bottom, physical pixels.
    pub rect: (i32, i32, i32, i32),
}

const PANEL_W: f32 = 259.0; // the minimap's width on the 1366 x 768 mockup
const PAD_X: f32 = 12.0;
const PAD_Y: f32 = 10.0;
const CONTENT_W: f32 = PANEL_W - 2.0 * PAD_X; // 235
const GAP: f32 = 10.0;
const CUE_H: f32 = 24.0;
const CUE_GAP: f32 = 6.0;
const FOES_H: f32 = 43.0; // 38 face + 5 for the key cap hanging below
const BUY_LINE: f32 = 1.0;
const BUY_PAD: f32 = 10.0;
const BUY_PRICES_H: f32 = 30.0;
const BUY_SAVING_H: f32 = 40.0;
const SCENE_STAGE_H: f32 = scene::HEIGHT;
const SCENE_SAY_H: f32 = 34.0;
const SCENE_H: f32 = SCENE_STAGE_H + SCENE_SAY_H; // 96
const SCENE_GAP: f32 = 8.0;
const REST_COL_GAP: f32 = 6.0;
const REST_ICON: f32 = 34.0;
const REST_PRICE_H: f32 = 18.0; // 15 px * 1.2
const REST_SMALL_H: f32 = 16.2; // 13.5 px * 1.2
const REST_FACES_H: f32 = 18.0;
const REST_GAP: f32 = 2.0;
const SKILLS_H: f32 = 24.0;
const STRONG_H: f32 = 28.0;
const BARS_H: f32 = 64.0;
const LOADING_W: f32 = 440.0;
const LOADING_PAD: f32 = 14.0;
const LOADING_RING: f32 = 6.0;
const LOADING_CARD_W: f32 = (LOADING_W - 2.0 * LOADING_RING - 2.0 * LOADING_PAD - SCENE_GAP) / 2.0; // 196
const LOADING_BOX_H: f32 = 2.0 * LOADING_PAD + SCENE_H; // 124
const LOADING_H: f32 = 2.0 * LOADING_RING + LOADING_BOX_H; // 136, and more with the bars
const LOADING_EMPTY_H: f32 = 2.0 * LOADING_RING + 2.0 * LOADING_PAD; // 40

fn cues_h(n: usize) -> f32 { let n = n.min(2) as f32; if n <= 0.0 { 0.0 } else { n * CUE_H + (n - 1.0) * CUE_GAP } }

fn buy_h(next: &Next) -> f32 {
    let content = match next {
        Next::Prices(v) => if v.is_empty() { 0.0 } else { BUY_PRICES_H },
        Next::Saving { .. } => BUY_SAVING_H,
    };
    BUY_LINE + BUY_PAD + content
}

fn rest_cell_h(l: &Later) -> f32 {
    let mut h = REST_ICON + REST_GAP + REST_PRICE_H;
    if !l.why.is_empty() {
        h += REST_GAP + REST_SMALL_H;
        if !l.against.is_empty() { h += REST_GAP + REST_FACES_H; }
    }
    h
}

fn rest_h(later: &[Later]) -> f32 { later.iter().take(3).map(rest_cell_h).fold(0.0, f32::max) }

fn scenes_h(n: usize) -> f32 { let n = n.min(2) as f32; if n <= 0.0 { 0.0 } else { n * SCENE_H + (n - 1.0) * SCENE_GAP } }

fn stacked_h(blocks: &[f32]) -> f32 { 2.0 * PAD_Y + blocks.iter().sum::<f32>() + GAP * blocks.len().saturating_sub(1) as f32 }

fn small_blocks(frame: &Frame) -> Vec<f32> {
    let mut hs = vec![];
    if !frame.cues.is_empty() { hs.push(cues_h(frame.cues.len())); }
    else if !frame.foes.is_empty() { hs.push(FOES_H); }
    if frame.strong.is_some() { hs.push(STRONG_H); }
    if let Some(n) = &frame.next { hs.push(buy_h(n)); }
    hs
}

fn full_blocks(frame: &Frame) -> Vec<f32> {
    let mut hs = vec![];
    if !frame.cues.is_empty() { hs.push(scenes_h(frame.cues.len())); }
    if frame.strong.is_some() { hs.push(STRONG_H); }
    if let Some(n) = &frame.next { hs.push(buy_h(n)); }
    if !frame.later.is_empty() { hs.push(rest_h(&frame.later)); }
    if frame.skills.is_some() { hs.push(SKILLS_H); }
    hs
}

/// Width and height of the panel for this frame, in physical pixels.
pub fn size(frame: &Frame, scale: f32) -> (i32, i32) {
    let s = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
    let h = match frame.show {
        Show::Loading => if frame.cues.is_empty() { LOADING_EMPTY_H } else { LOADING_H + if frame.strong.is_some() { SCENE_GAP + BARS_H } else { 0.0 } },
        Show::Small => stacked_h(&small_blocks(frame)),
        Show::Full => stacked_h(&full_blocks(frame)),
    };
    let w = if frame.show == Show::Loading { LOADING_W } else { PANEL_W };
    ((w * s).round().max(1.0) as i32, (h * s).round().max(1.0) as i32)
}

/// 1.0 at 768 px high with the minimap 259 px wide. `minimap` scales the panel with a resized minimap.
pub fn scale(game_height: i32, minimap: f32) -> f32 {
    let h = if game_height > 0 { game_height as f32 / 768.0 } else { 1.0 };
    let m = if minimap.is_finite() && minimap > 0.0 { minimap } else { 1.0 };
    (h * m).max(0.05)
}

/// Where the panel sits inside the game's client area (left, top, right, bottom, physical pixels).
/// Flush with the minimap's side, above the ally portraits, growing upwards; Loading is centred.
pub fn place(show: Show, size: (i32, i32), game: (i32, i32, i32, i32), minimap: f32, left: bool) -> (i32, i32) {
    let (gl, gt, gr, gb) = game;
    let gw = (gr - gl).max(1);
    let gh = (gb - gt).max(1);
    let (w, h) = size;
    let m = if minimap.is_finite() && minimap > 0.0 { minimap } else { 1.0 };
    let (x, y) = match show {
        Show::Loading => (gl + (gw - w) / 2, gt + (gh - h) / 2),
        Show::Small | Show::Full => {
            let hs = gh as f32 / 768.0;
            // 312/768 of the height above the bottom in the mockup; more if the minimap is bigger.
            let base = 312.0 * hs;
            let above_minimap = (259.0 * m + 53.0) * hs;
            let bottom_gap = base.max(above_minimap).round() as i32;
            let x = if left { gl } else { gr - w };
            (x, gb - bottom_gap - h)
        }
    };
    let x = x.clamp(gl, (gr - w).max(gl));
    let y = y.clamp(gt, (gb - h).max(gt));
    (x, y)
}

pub struct Painter {
    fonts: HashMap<(i32, bool), GpFont>,
    icons: HashMap<(Icon, i32), GpImage>,
    format: GpStringFormat,
    regular: Option<GpFontFamily>,
    semibold: Option<GpFontFamily>,
    _faces: Faces, // after the families made from it
    _token: Token, // last: GDI+ shuts down after every object above is gone
}

pub struct Panel {
    hwnd: isize,
    /// Window handles belong to the thread that made them; this stops Panel moving between threads.
    _thread: std::marker::PhantomData<*mut c_void>,
}

// ---------------------------------------------------------------------------------------------
// The window's colours (ARGB, as GDI+ wants them)
// ---------------------------------------------------------------------------------------------

const GROUND: u32 = 0xFF121315;
const RAISED: u32 = 0xFF232428;
const RAISED_DARK: u32 = 0xFF18191C;
const TEXT: u32 = 0xFFEFF0F2;
const DIM: u32 = 0xFFA3A6AC;
const ACCENT: u32 = 0xFFDDDEE1;
const INK: u32 = 0xFF121315;
const GOOD: u32 = 0xFF72CF90;
const HARD: u32 = 0xFFF9836B;
const GOLD: u32 = 0xFFE2BE72;
const LOAD_RING: u32 = 0xFF0A0B0C;

fn fade(color: u32, a: f32) -> u32 {
    let alpha = ((color >> 24) as f32 * a.clamp(0.0, 1.0)).round().clamp(0.0, 255.0) as u32;
    (color & 0x00FF_FFFF) | (alpha << 24)
}

/// "2,000" from 2000.
fn gold(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 { out.push(','); }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

// ---------------------------------------------------------------------------------------------
// Window and GDI+ declarations (windows-sys only has Foundation, Security and Threading built in)
// ---------------------------------------------------------------------------------------------

type WndProc = unsafe extern "system" fn(isize, u32, usize, isize) -> isize;

#[repr(C)]
struct Point { x: i32, y: i32 }
#[repr(C)]
struct Size { cx: i32, cy: i32 }
#[repr(C)]
struct Rect { left: i32, top: i32, right: i32, bottom: i32 }
#[repr(C)]
struct BlendFunction { blend_op: u8, blend_flags: u8, source_constant_alpha: u8, alpha_format: u8 }
#[repr(C)]
struct Msg { hwnd: isize, message: u32, wparam: usize, lparam: isize, time: u32, pt: Point, private: u32 }
#[repr(C)]
struct WndClassEx {
    cb_size: u32,
    style: u32,
    wnd_proc: Option<WndProc>,
    cls_extra: i32,
    wnd_extra: i32,
    instance: isize,
    icon: isize,
    cursor: isize,
    background: isize,
    menu_name: *const u16,
    class_name: *const u16,
    icon_small: isize,
}
#[repr(C)]
struct BitmapInfoHeader {
    size: u32, width: i32, height: i32, planes: u16, bit_count: u16, compression: u32,
    size_image: u32, x_ppm: i32, y_ppm: i32, used: u32, important: u32,
}
#[repr(C)]
struct BitmapInfo { header: BitmapInfoHeader, colors: [u32; 1] }

const WS_POPUP: u32 = 0x8000_0000;
const WS_EX_LAYERED: u32 = 0x0008_0000;
const WS_EX_TRANSPARENT: u32 = 0x0000_0020;
const WS_EX_TOPMOST: u32 = 0x0000_0008;
const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
const SW_HIDE: i32 = 0;
const SW_SHOWNOACTIVATE: i32 = 4;
const ULW_ALPHA: u32 = 2;
#[cfg(test)]
const GWL_EXSTYLE: i32 = -20;
const PM_REMOVE: u32 = 1;
const DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2: isize = -4;
const VK_TAB: i32 = 0x09;
#[cfg(test)]
const GR_GDIOBJECTS: u32 = 0;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> isize;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn SetThreadDpiAwarenessContext(ctx: isize) -> isize;
    fn GetForegroundWindow() -> isize;
    fn GetClassNameW(hwnd: isize, buf: *mut u16, max: i32) -> i32;
    fn IsIconic(hwnd: isize) -> i32;
    fn GetClientRect(hwnd: isize, rect: *mut Rect) -> i32;
    fn ClientToScreen(hwnd: isize, pt: *mut Point) -> i32;
    fn GetAsyncKeyState(key: i32) -> i16;
    fn RegisterClassExW(wc: *const WndClassEx) -> u16;
    fn CreateWindowExW(ex: u32, class: *const u16, title: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, instance: isize, param: *mut c_void) -> isize;
    fn DestroyWindow(hwnd: isize) -> i32;
    fn ShowWindow(hwnd: isize, cmd: i32) -> i32;
    fn IsWindowVisible(hwnd: isize) -> i32;
    fn UpdateLayeredWindow(hwnd: isize, dst: isize, dst_pt: *const Point, size: *const Size, src: isize, src_pt: *const Point, key: u32, blend: *const BlendFunction, flags: u32) -> i32;
    fn GetDC(hwnd: isize) -> isize;
    fn ReleaseDC(hwnd: isize, dc: isize) -> i32;
    fn PeekMessageW(msg: *mut Msg, hwnd: isize, min: u32, max: u32, remove: u32) -> i32;
    fn TranslateMessage(msg: *const Msg) -> i32;
    fn DispatchMessageW(msg: *const Msg) -> isize;
    fn DefWindowProcW(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> isize;
    #[cfg(test)]
    fn GetWindowLongW(hwnd: isize, index: i32) -> i32;
    #[cfg(test)]
    fn GetGuiResources(process: *mut c_void, flags: u32) -> u32;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateCompatibleDC(dc: isize) -> isize;
    fn DeleteDC(dc: isize) -> i32;
    fn SelectObject(dc: isize, obj: isize) -> isize;
    fn DeleteObject(obj: isize) -> i32;
    fn CreateDIBSection(dc: isize, bmi: *const BitmapInfo, usage: u32, bits: *mut *mut c_void, section: isize, offset: u32) -> isize;
    fn GdiFlush() -> i32;
}

#[link(name = "shlwapi")]
unsafe extern "system" {
    fn SHCreateMemStream(init: *const u8, size: u32) -> *mut c_void;
}

const PIXEL_FORMAT_PARGB: i32 = 0x000E_200B;
#[cfg(test)]
const PIXEL_FORMAT_ARGB: i32 = 0x0026_200A;
const UNIT_PIXEL: i32 = 2;
const SMOOTHING_ANTIALIAS: i32 = 4;
const PIXEL_OFFSET_HIGH_QUALITY: i32 = 2;
const INTERPOLATION_HIGH_QUALITY_BICUBIC: i32 = 7;
const TEXT_RENDER_ANTIALIAS_GRID_FIT: i32 = 3;
const COMPOSITING_SOURCE_OVER: i32 = 0;
const COMPOSITING_QUALITY_HIGH: i32 = 2;
const FLUSH_SYNC: i32 = 1;

#[repr(C)]
struct StartupInput { version: u32, debug_callback: *const c_void, suppress_bg: i32, suppress_ext: i32 }
#[repr(C)]
#[derive(Clone, Copy)]
struct RectF { x: f32, y: f32, width: f32, height: f32 }
#[repr(C)]
#[derive(Clone, Copy)]
struct ColorMatrix { m: [[f32; 5]; 5] }
#[cfg(test)]
#[repr(C)]
struct Guid { data1: u32, data2: u16, data3: u16, data4: [u8; 8] }

const IDENTITY_MATRIX: ColorMatrix = ColorMatrix { m: [
    [1.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 1.0],
] };
// CSS filter: grayscale(1) brightness(.5): grey luminance times one half.
const GRAY_MATRIX: ColorMatrix = ColorMatrix { m: [
    [0.1063, 0.3576, 0.0361, 0.0, 0.0],
    [0.1063, 0.3576, 0.0361, 0.0, 0.0],
    [0.1063, 0.3576, 0.0361, 0.0, 0.0],
    [0.0, 0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 1.0],
] };
#[cfg(test)]
// Windows' PNG encoder, {557CF406-1A04-11D3-9A73-0000F81EF32E}.
const PNG_ENCODER: Guid = Guid { data1: 0x557C_F406, data2: 0x1A04, data3: 0x11D3, data4: [0x9A, 0x73, 0x00, 0x00, 0xF8, 0x1E, 0xF3, 0x2E] };

#[link(name = "gdiplus")]
unsafe extern "system" {
    fn GdiplusStartup(token: *mut usize, input: *const StartupInput, output: *mut c_void) -> i32;
    fn GdiplusShutdown(token: usize);
    fn GdipCreateBitmapFromScan0(width: i32, height: i32, stride: i32, format: i32, scan0: *mut u32, bitmap: *mut *mut c_void) -> i32;
    fn GdipCreateBitmapFromStream(stream: *mut c_void, bitmap: *mut *mut c_void) -> i32;
    fn GdipDisposeImage(image: *mut c_void) -> i32;
    fn GdipGetImageWidth(image: *mut c_void, width: *mut u32) -> i32;
    fn GdipGetImageHeight(image: *mut c_void, height: *mut u32) -> i32;
    fn GdipGetImageGraphicsContext(image: *mut c_void, graphics: *mut *mut c_void) -> i32;
    fn GdipDeleteGraphics(graphics: *mut c_void) -> i32;
    fn GdipSetSmoothingMode(graphics: *mut c_void, mode: i32) -> i32;
    fn GdipSetInterpolationMode(graphics: *mut c_void, mode: i32) -> i32;
    fn GdipSetPixelOffsetMode(graphics: *mut c_void, mode: i32) -> i32;
    fn GdipSetTextRenderingHint(graphics: *mut c_void, mode: i32) -> i32;
    fn GdipSetCompositingMode(graphics: *mut c_void, mode: i32) -> i32;
    fn GdipSetCompositingQuality(graphics: *mut c_void, quality: i32) -> i32;
    fn GdipGraphicsClear(graphics: *mut c_void, color: u32) -> i32;
    fn GdipFlush(graphics: *mut c_void, intention: i32) -> i32;
    fn GdipCreateSolidFill(color: u32, brush: *mut *mut c_void) -> i32;
    fn GdipDeleteBrush(brush: *mut c_void) -> i32;
    fn GdipCreatePen1(color: u32, width: f32, unit: i32, pen: *mut *mut c_void) -> i32;
    fn GdipDeletePen(pen: *mut c_void) -> i32;
    fn GdipCreatePath(fill_mode: i32, path: *mut *mut c_void) -> i32;
    fn GdipDeletePath(path: *mut c_void) -> i32;
    fn GdipAddPathArc(path: *mut c_void, x: f32, y: f32, width: f32, height: f32, start: f32, sweep: f32) -> i32;
    fn GdipAddPathLine(path: *mut c_void, x1: f32, y1: f32, x2: f32, y2: f32) -> i32;
    fn GdipAddPathEllipse(path: *mut c_void, x: f32, y: f32, width: f32, height: f32) -> i32;
    fn GdipAddPathRectangle(path: *mut c_void, x: f32, y: f32, width: f32, height: f32) -> i32;
    fn GdipClosePathFigure(path: *mut c_void) -> i32;
    fn GdipDrawPath(graphics: *mut c_void, pen: *mut c_void, path: *mut c_void) -> i32;
    fn GdipFillPath(graphics: *mut c_void, brush: *mut c_void, path: *mut c_void) -> i32;
    fn GdipFillRectangle(graphics: *mut c_void, brush: *mut c_void, x: f32, y: f32, width: f32, height: f32) -> i32;
    fn GdipFillEllipse(graphics: *mut c_void, brush: *mut c_void, x: f32, y: f32, width: f32, height: f32) -> i32;
    fn GdipDrawEllipse(graphics: *mut c_void, pen: *mut c_void, x: f32, y: f32, width: f32, height: f32) -> i32;
    fn GdipSetClipPath(graphics: *mut c_void, path: *mut c_void, combine: i32) -> i32;
    fn GdipSetClipRect(graphics: *mut c_void, x: f32, y: f32, width: f32, height: f32, combine: i32) -> i32;
    fn GdipResetClip(graphics: *mut c_void) -> i32;
    fn GdipDrawImageRectRectI(graphics: *mut c_void, image: *mut c_void, dx: i32, dy: i32, dw: i32, dh: i32, sx: i32, sy: i32, sw: i32, sh: i32, unit: i32, attrs: *mut c_void, callback: *mut c_void, data: *mut c_void) -> i32;
    fn GdipCreateImageAttributes(attrs: *mut *mut c_void) -> i32;
    fn GdipDisposeImageAttributes(attrs: *mut c_void) -> i32;
    fn GdipSetImageAttributesColorMatrix(attrs: *mut c_void, kind: i32, enable: i32, matrix: *const ColorMatrix, gray: *const ColorMatrix, flags: i32) -> i32;
    fn GdipCreateFontFamilyFromName(name: *const u16, collection: *mut c_void, family: *mut *mut c_void) -> i32;
    fn GdipNewPrivateFontCollection(collection: *mut *mut c_void) -> i32;
    fn GdipDeletePrivateFontCollection(collection: *mut *mut c_void) -> i32;
    fn GdipPrivateAddMemoryFont(collection: *mut c_void, memory: *const c_void, length: i32) -> i32;
    fn GdipDeleteFontFamily(family: *mut c_void) -> i32;
    fn GdipCreateFont(family: *const c_void, em_size: f32, style: i32, unit: i32, font: *mut *mut c_void) -> i32;
    fn GdipDeleteFont(font: *mut c_void) -> i32;
    fn GdipMeasureString(graphics: *mut c_void, text: *const u16, length: i32, font: *const c_void, layout: *const RectF, format: *const c_void, bounds: *mut RectF, fitted: *mut i32, lines: *mut i32) -> i32;
    fn GdipDrawString(graphics: *mut c_void, text: *const u16, length: i32, font: *const c_void, layout: *const RectF, format: *const c_void, brush: *const c_void) -> i32;
    fn GdipCreateStringFormat(flags: i32, language: u16, format: *mut *mut c_void) -> i32;
    fn GdipSetStringFormatFlags(format: *mut c_void, flags: i32) -> i32;
    fn GdipCloneStringFormat(format: *const c_void, cloned: *mut *mut c_void) -> i32;
    fn GdipDeleteStringFormat(format: *mut c_void) -> i32;
    fn GdipStringFormatGetGenericTypographic(format: *mut *mut c_void) -> i32;
    #[cfg(test)]
    fn GdipSaveImageToFile(image: *mut c_void, filename: *const u16, encoder: *const Guid, params: *mut c_void) -> i32;
}

// RAII wrappers so every GDI+ object is freed on every path, including early returns.
struct Token(usize);
impl Drop for Token { fn drop(&mut self) { /* SAFETY: token came from GdiplusStartup and is shut down once. */ unsafe { GdiplusShutdown(self.0); } } }
struct GpImage(*mut c_void);
impl Drop for GpImage { fn drop(&mut self) { if !self.0.is_null() { /* SAFETY: live GDI+ bitmap, disposed once. */ unsafe { GdipDisposeImage(self.0); } } } }
struct GpGraphics(*mut c_void);
impl Drop for GpGraphics { fn drop(&mut self) { if !self.0.is_null() { /* SAFETY: live GDI+ graphics context, deleted once. */ unsafe { GdipDeleteGraphics(self.0); } } } }
struct GpBrush(*mut c_void);
impl Drop for GpBrush { fn drop(&mut self) { if !self.0.is_null() { /* SAFETY: live GDI+ brush, deleted once. */ unsafe { GdipDeleteBrush(self.0); } } } }
struct GpPen(*mut c_void);
impl Drop for GpPen { fn drop(&mut self) { if !self.0.is_null() { /* SAFETY: live GDI+ pen, deleted once. */ unsafe { GdipDeletePen(self.0); } } } }
struct GpPath(*mut c_void);
impl Drop for GpPath { fn drop(&mut self) { if !self.0.is_null() { /* SAFETY: live GDI+ path, deleted once. */ unsafe { GdipDeletePath(self.0); } } } }
struct GpFont(*mut c_void);
impl Drop for GpFont { fn drop(&mut self) { if !self.0.is_null() { /* SAFETY: live GDI+ font, deleted once. */ unsafe { GdipDeleteFont(self.0); } } } }
struct GpFontFamily(*mut c_void);
impl Drop for GpFontFamily { fn drop(&mut self) { if !self.0.is_null() { /* SAFETY: live GDI+ font family, deleted once. */ unsafe { GdipDeleteFontFamily(self.0); } } } }
struct Faces(*mut c_void);
impl Drop for Faces { fn drop(&mut self) { if !self.0.is_null() { /* SAFETY: live private font collection, deleted once, after its families. */ unsafe { GdipDeletePrivateFontCollection(&mut self.0); } } } }
struct GpStringFormat(*mut c_void);
impl Drop for GpStringFormat { fn drop(&mut self) { if !self.0.is_null() { /* SAFETY: live cloned GDI+ format, deleted once. */ unsafe { GdipDeleteStringFormat(self.0); } } } }
struct GpAttrs(*mut c_void);
impl Drop for GpAttrs { fn drop(&mut self) { if !self.0.is_null() { /* SAFETY: live GDI+ image attributes, disposed once. */ unsafe { GdipDisposeImageAttributes(self.0); } } } }

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

// ---------------------------------------------------------------------------------------------
// Icons: decode PNG bytes once and keep a scaled copy per (icon, pixel size)
// ---------------------------------------------------------------------------------------------

fn scale_bitmap(src: *mut c_void, px: i32) -> Option<GpImage> {
    let (mut w, mut h) = (0u32, 0u32);
    // SAFETY: src is a live GDI+ bitmap; w and h are valid out-pointers.
    if unsafe { GdipGetImageWidth(src, &mut w) } != 0 || unsafe { GdipGetImageHeight(src, &mut h) } != 0 || w == 0 || h == 0 { return None; }
    let mut raw: *mut c_void = std::ptr::null_mut();
    // SAFETY: creates a px by px PARGB bitmap owned by GDI+ (scan0 null) or fails.
    if unsafe { GdipCreateBitmapFromScan0(px, px, px * 4, PIXEL_FORMAT_PARGB, std::ptr::null_mut(), &mut raw) } != 0 || raw.is_null() { return None; }
    let dst = GpImage(raw);
    let mut gfx_raw: *mut c_void = std::ptr::null_mut();
    // SAFETY: dst is live; GDI+ returns a graphics context or fails.
    if unsafe { GdipGetImageGraphicsContext(dst.0, &mut gfx_raw) } != 0 || gfx_raw.is_null() { return None; }
    let gfx = GpGraphics(gfx_raw);
    // SAFETY: live graphics, source bitmap and target; enum values are the documented GDI+ ones.
    unsafe {
        GdipSetInterpolationMode(gfx.0, INTERPOLATION_HIGH_QUALITY_BICUBIC);
        GdipSetSmoothingMode(gfx.0, SMOOTHING_ANTIALIAS);
        GdipSetCompositingMode(gfx.0, COMPOSITING_SOURCE_OVER);
        GdipSetCompositingQuality(gfx.0, COMPOSITING_QUALITY_HIGH);
        GdipGraphicsClear(gfx.0, 0);
        GdipDrawImageRectRectI(gfx.0, src, 0, 0, px, px, 0, 0, w as i32, h as i32, UNIT_PIXEL, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
        GdipFlush(gfx.0, FLUSH_SYNC);
    }
    drop(gfx);
    Some(dst)
}

/// The middle of a champion's art, `w` by `h`, as RGBA. Windows reads the JPEG, as the window's own library is built without.
pub fn art(jpeg: &[u8], w: i32, h: i32) -> Option<Vec<u8>> {
    let input = StartupInput { version: 1, debug_callback: std::ptr::null(), suppress_bg: 0, suppress_ext: 0 };
    let mut token = 0usize;
    // SAFETY: input is the documented 1.0 startup struct; null output is allowed. Token outlives the bitmaps below.
    if unsafe { GdiplusStartup(&mut token, &input, std::ptr::null_mut()) } != 0 || token == 0 { return None }
    let _token = Token(token);
    let src = decode(jpeg)?;
    let (mut sw, mut sh) = (0u32, 0u32);
    // SAFETY: src is live and the out-pointers are valid.
    if unsafe { GdipGetImageWidth(src.0, &mut sw) } != 0 || unsafe { GdipGetImageHeight(src.0, &mut sh) } != 0 || sw < 100 || sh < 100 { return None }
    // Riot centres these on the champion, with the face in the upper half.
    let high = sh as i32 * 5 / 6;
    let wide = (high * w / h).min(sw as i32);
    let mut out = vec![0u32; (w * h) as usize];
    let (mut raw, mut gfx): (*mut c_void, *mut c_void) = (std::ptr::null_mut(), std::ptr::null_mut());
    // SAFETY: the bitmap borrows `out`, which is w * h pixels and outlives it; both objects are freed by their wrappers.
    unsafe {
        if GdipCreateBitmapFromScan0(w, h, w * 4, PIXEL_FORMAT_PARGB, out.as_mut_ptr(), &mut raw) != 0 || raw.is_null() { return None }
        let dst = GpImage(raw);
        if GdipGetImageGraphicsContext(dst.0, &mut gfx) != 0 || gfx.is_null() { return None }
        let gfx = GpGraphics(gfx);
        GdipSetInterpolationMode(gfx.0, INTERPOLATION_HIGH_QUALITY_BICUBIC);
        let ok = GdipDrawImageRectRectI(gfx.0, src.0, 0, 0, w, h, (sw as i32 - wide) / 2, 0, wide, high, UNIT_PIXEL, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
        GdipFlush(gfx.0, FLUSH_SYNC);
        if ok != 0 { return None }
    }
    Some(out.into_iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, p as u8, 255]).collect())
}

fn decode_scaled(bytes: &[u8], px: i32) -> Option<GpImage> {
    if px <= 0 { return None }
    let src = decode(bytes)?;
    scale_bitmap(src.0, px)
}

fn decode(bytes: &[u8]) -> Option<GpImage> {
    if bytes.is_empty() || bytes.len() > u32::MAX as usize { return None; }
    // SAFETY: SHCreateMemStream reads `bytes` of the given length and returns a COM stream or null.
    let stream = unsafe { SHCreateMemStream(bytes.as_ptr(), bytes.len() as u32) };
    if stream.is_null() { return None; }
    // GDI+ takes over that one stream reference and releases it with the decoded bitmap;
    // releasing it here as well double-frees the stream and crashes.
    let mut src: *mut c_void = std::ptr::null_mut();
    // SAFETY: stream is a live IStream; GDI+ either decodes a bitmap or fails cleanly.
    let st = unsafe { GdipCreateBitmapFromStream(stream, &mut src) };
    (st == 0 && !src.is_null()).then_some(GpImage(src))
}

impl Painter {
    pub fn new() -> Option<Painter> {
        let input = StartupInput { version: 1, debug_callback: std::ptr::null(), suppress_bg: 0, suppress_ext: 0 };
        let mut token = 0usize;
        // SAFETY: input is the documented 1.0 startup struct; null output is allowed.
        if unsafe { GdiplusStartup(&mut token, &input, std::ptr::null_mut()) } != 0 || token == 0 { return None; }
        let token = Token(token);
        // The same font as the window, from inside the exe. Windows' own stands in if that ever fails.
        let mut faces = Faces(std::ptr::null_mut());
        // SAFETY: writes one collection, freed by Faces; the font bytes are static and their lengths exact.
        unsafe {
            if GdipNewPrivateFontCollection(&mut faces.0) == 0 && !faces.0.is_null() {
                for f in [&include_bytes!("../../assets/Barlow-Medium.ttf")[..], &include_bytes!("../../assets/Barlow-SemiBold.ttf")[..]] { GdipPrivateAddMemoryFont(faces.0, f.as_ptr().cast(), f.len() as i32); }
            }
        }
        let family = |name: &str, from: *mut c_void| -> Option<GpFontFamily> {
            let w = wide(name);
            let mut raw: *mut c_void = std::ptr::null_mut();
            // SAFETY: name is NUL-terminated; the collection is live, or null for installed fonts; freed by GpFontFamily.
            let st = unsafe { GdipCreateFontFamilyFromName(w.as_ptr(), from, &mut raw) };
            (st == 0 && !raw.is_null()).then_some(GpFontFamily(raw))
        };
        let own = |name| if faces.0.is_null() { None } else { family(name, faces.0) };
        let (regular, semibold) = match (own("Barlow Medium"), own("Barlow SemiBold")) {
            (Some(r), Some(s)) => (r, Some(s)),
            _ => (family("Segoe UI", std::ptr::null_mut())?, family("Segoe UI Semibold", std::ptr::null_mut())),
        };
        let mut format = None;
        let mut generic: *mut c_void = std::ptr::null_mut();
        // SAFETY: asks GDI+ for its shared typographic format; it stays owned by GDI+, we clone it.
        if unsafe { GdipStringFormatGetGenericTypographic(&mut generic) } == 0 && !generic.is_null() {
            let mut cloned: *mut c_void = std::ptr::null_mut();
            // SAFETY: generic is a live format; cloned is owned and deleted by GpStringFormat.
            if unsafe { GdipCloneStringFormat(generic, &mut cloned) } == 0 && !cloned.is_null() { format = Some(GpStringFormat(cloned)); }
        }
        if format.is_none() {
            let mut raw: *mut c_void = std::ptr::null_mut();
            // SAFETY: creates an owned StringFormat or fails.
            if unsafe { GdipCreateStringFormat(0, 0, &mut raw) } == 0 && !raw.is_null() {
                // SAFETY: raw is a live format; NoWrap|NoClip.
                unsafe { GdipSetStringFormatFlags(raw, 0x1000 | 0x4000); }
                format = Some(GpStringFormat(raw));
            }
        }
        let format = format?;
        Some(Painter { fonts: HashMap::new(), icons: HashMap::new(), format, regular: Some(regular), semibold, _faces: faces, _token: token })
    }

    fn font(&mut self, px: f32, semi: bool) -> *mut c_void {
        if px <= 0.0 { return std::ptr::null_mut(); }
        let key = ((px * 100.0).round() as i32, semi);
        if !self.fonts.contains_key(&key) {
            let Some(family) = (if semi { self.semibold.as_ref().or(self.regular.as_ref()) } else { self.regular.as_ref() }) else { return std::ptr::null_mut(); };
            let style = if semi && self.semibold.is_none() { 1 } else { 0 };
            let mut raw: *mut c_void = std::ptr::null_mut();
            // SAFETY: family is live, size positive, unit Pixel; owned and freed by GpFont.
            let st = unsafe { GdipCreateFont(family.0, px, style, UNIT_PIXEL, &mut raw) };
            if st != 0 || raw.is_null() { return std::ptr::null_mut(); }
            self.fonts.insert(key, GpFont(raw));
        }
        self.fonts.get(&key).map_or(std::ptr::null_mut(), |f| f.0)
    }

    fn icon(&mut self, icon: Icon, px: i32, bytes: &dyn Fn(Icon) -> Option<Vec<u8>>) -> Option<*mut c_void> {
        if px <= 0 { return None; }
        let key = (icon, px);
        if !self.icons.contains_key(&key) {
            // One that's missing may still be on its way, so only good ones are remembered.
            self.icons.insert(key, bytes(icon).and_then(|b| decode_scaled(&b, px))?);
        }
        self.icons.get(&key).map(|i| i.0)
    }

    /// Premultiplied BGRA pixels, top row first. `t` is the scene's time in seconds, None for a still.
    pub fn draw(&mut self, frame: &Frame, scale: f32, t: Option<f32>, icons: &dyn Fn(Icon) -> Option<Vec<u8>>) -> Image {
        let s = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
        let (width, height) = size(frame, s);
        let mut pixels = vec![0u32; (width as usize) * (height as usize)];
        // A changed scale changes every icon size; drop old copies rather than grow forever.
        if self.icons.len() > 160 { self.icons.clear(); }
        if self.fonts.len() > 128 { self.fonts.clear(); }
        let mut raw: *mut c_void = std::ptr::null_mut();
        // SAFETY: pixels holds width*height premultiplied BGRA words for as long as the bitmap lives.
        if unsafe { GdipCreateBitmapFromScan0(width, height, width * 4, PIXEL_FORMAT_PARGB, pixels.as_mut_ptr(), &mut raw) } != 0 || raw.is_null() {
            return Image { width, height, pixels };
        }
        let bitmap = GpImage(raw);
        let mut gfx_raw: *mut c_void = std::ptr::null_mut();
        // SAFETY: bitmap is live; GDI+ returns its graphics context or fails.
        if unsafe { GdipGetImageGraphicsContext(bitmap.0, &mut gfx_raw) } != 0 || gfx_raw.is_null() {
            return Image { width, height, pixels };
        }
        let graphics = GpGraphics(gfx_raw);
        // SAFETY: live graphics; documented GDI+ enum values; clear to transparent.
        unsafe {
            GdipSetSmoothingMode(graphics.0, SMOOTHING_ANTIALIAS);
            GdipSetPixelOffsetMode(graphics.0, PIXEL_OFFSET_HIGH_QUALITY);
            GdipSetInterpolationMode(graphics.0, INTERPOLATION_HIGH_QUALITY_BICUBIC);
            GdipSetTextRenderingHint(graphics.0, TEXT_RENDER_ANTIALIAS_GRID_FIT);
            GdipSetCompositingMode(graphics.0, COMPOSITING_SOURCE_OVER);
            GdipSetCompositingQuality(graphics.0, COMPOSITING_QUALITY_HIGH);
            GdipGraphicsClear(graphics.0, 0);
        }
        {
            let mut ctx = Ctx { p: self, g: graphics.0, s, icons };
            ctx.frame(frame, t);
            // SAFETY: live graphics; wait for all drawing before reading the pixels back.
            unsafe { GdipFlush(graphics.0, FLUSH_SYNC); }
        }
        drop(graphics);
        drop(bitmap);
        Image { width, height, pixels }
    }

    #[cfg(test)]
    pub fn save_png(&self, image: &Image, path: &Path) -> bool {
        let (w, h) = (image.width, image.height);
        if w <= 0 || h <= 0 || image.pixels.len() < (w as usize) * (h as usize) { return false; }
        // PNG stores straight alpha; GDI+ is given straight pixels so the encoder needs no guess.
        let mut straight: Vec<u32> = image.pixels.iter().map(|&p| {
            let a = p >> 24;
            if a == 0 { return 0; }
            let un = |c: u32| ((c * 255 + a / 2) / a).min(255);
            (a << 24) | (un((p >> 16) & 255) << 16) | (un((p >> 8) & 255) << 8) | un(p & 255)
        }).collect();
        let mut raw: *mut c_void = std::ptr::null_mut();
        // SAFETY: straight holds w*h ARGB words for the bitmap's lifetime.
        if unsafe { GdipCreateBitmapFromScan0(w, h, w * 4, PIXEL_FORMAT_ARGB, straight.as_mut_ptr(), &mut raw) } != 0 || raw.is_null() { return false; }
        let bitmap = GpImage(raw);
        let filename = wide(&path.to_string_lossy());
        // SAFETY: bitmap is live, filename is NUL-terminated, PNG_ENCODER is a valid CLSID.
        let ok = unsafe { GdipSaveImageToFile(bitmap.0, filename.as_ptr(), &PNG_ENCODER, std::ptr::null_mut()) } == 0;
        drop(bitmap);
        straight.clear();
        ok
    }
}

// ---------------------------------------------------------------------------------------------
// Drawing
// ---------------------------------------------------------------------------------------------

struct Ctx<'a> {
    p: &'a mut Painter,
    g: *mut c_void,
    s: f32,
    icons: &'a dyn Fn(Icon) -> Option<Vec<u8>>,
}

impl Ctx<'_> {
    fn frame(&mut self, frame: &Frame, t: Option<f32>) {
        match frame.show {
            Show::Loading => self.loading(frame, t.unwrap_or(0.0)),
            Show::Small => self.small(frame),
            Show::Full => self.full(frame, t),
        }
    }

    fn small(&mut self, frame: &Frame) {
        let (w, h) = size(frame, self.s);
        self.round_rect(GROUND, 0.0, 0.0, w as f32 / self.s, h as f32 / self.s, 6.0);
        let mut y = PAD_Y;
        let mut any = false;
        if !frame.cues.is_empty() {
            self.cues(frame.enemy, frame.cues, PAD_X, y);
            y += cues_h(frame.cues.len());
            any = true;
        } else if !frame.foes.is_empty() {
            self.foes(&frame.foes, PAD_X, y);
            y += FOES_H;
            any = true;
        }
        if let Some(strong) = &frame.strong {
            if any { y += GAP; }
            self.curve(strong, PAD_X, y, CONTENT_W, STRONG_H);
            y += STRONG_H;
            any = true;
        }
        if let Some(next) = &frame.next {
            if any { y += GAP; }
            let _ = self.buy(next, PAD_X, y);
        }
    }

    fn full(&mut self, frame: &Frame, t: Option<f32>) {
        let (w, h) = size(frame, self.s);
        self.round_rect(GROUND, 0.0, 0.0, w as f32 / self.s, h as f32 / self.s, 6.0);
        let mut y = PAD_Y;
        let mut any = false;
        if !frame.cues.is_empty() {
            for (i, cue) in frame.cues.iter().take(2).enumerate() {
                self.scene(frame.enemy, cue, PAD_X, y + i as f32 * (SCENE_H + SCENE_GAP), CONTENT_W, t);
            }
            y += scenes_h(frame.cues.len());
            any = true;
        }
        if let Some(strong) = &frame.strong {
            if any { y += GAP; }
            self.curve(strong, PAD_X, y, CONTENT_W, STRONG_H);
            y += STRONG_H;
            any = true;
        }
        if let Some(next) = &frame.next {
            if any { y += GAP; }
            y += self.buy(next, PAD_X, y);
            any = true;
        }
        if !frame.later.is_empty() {
            if any { y += GAP; }
            y += self.rest(&frame.later, PAD_X, y);
            any = true;
        }
        if let Some((label, keys)) = &frame.skills {
            if any { y += GAP; }
            self.skills(label, keys, PAD_X, y);
        }
    }

    fn loading(&mut self, frame: &Frame, t: f32) {
        let (w, h) = size(frame, self.s);
        let (lw, lh) = (w as f32 / self.s, h as f32 / self.s);
        self.round_rect(LOAD_RING, 0.0, 0.0, lw, lh, 12.0);
        self.round_rect(GROUND, LOADING_RING, LOADING_RING, lw - 2.0 * LOADING_RING, lh - 2.0 * LOADING_RING, 6.0);
        let n = frame.cues.len().min(2);
        if n == 0 { return; }
        let x0 = LOADING_RING + LOADING_PAD;
        let y0 = LOADING_RING + LOADING_PAD;
        for (i, cue) in frame.cues.iter().take(2).enumerate() {
            self.scene(frame.enemy, cue, x0 + i as f32 * (LOADING_CARD_W + SCENE_GAP), y0, LOADING_CARD_W, Some(t));
        }
        if let Some(strong) = &frame.strong { self.face_off(frame.enemy, strong, x0, y0 + SCENE_H + SCENE_GAP, 2.0 * LOADING_CARD_W + SCENE_GAP) }
    }

    /// Who's stronger over the levels: green above the middle is you, red below it is them. A line marks about now.
    fn curve(&mut self, strong: &Strong, x: f32, y: f32, width: f32, high: f32) {
        let z = self.s;
        let at = |level: f32, v: f32| (x + (level - 1.0) / 17.0 * width, y + v * high);
        let power::Drawn { middle, pieces } = power::drawn(&strong.curve);
        for (up, points) in &pieces {
            let (first, last) = (points[0], points[points.len() - 1]);
            let area: Vec<(f32, f32)> = [at(first[0], middle)].into_iter().chain(points.iter().map(|p| at(p[0], p[1]))).chain([at(last[0], middle)]).collect();
            self.shape(fade(if *up { GOOD } else { HARD }, 0.4), &area, None);
        }
        self.round_rect(fade(DIM, 0.5), x, y + middle * high - 0.5, width, 1.0, 0.0);
        for (up, points) in &pieces { self.shape(if *up { GOOD } else { HARD }, &points.iter().map(|p| at(p[0], p[1])).collect::<Vec<_>>(), Some(2.0 * z)) }
        if let Some(now) = strong.now {
            let v = pieces.iter().flat_map(|p| &p.1).min_by(|a, b| (a[0] - now).abs().total_cmp(&(b[0] - now).abs())).map_or(middle, |p| p[1]);
            let (cx, cy) = at(now, v);
            self.round_rect(fade(TEXT, 0.5), cx - 0.75, y, 1.5, high, 0.0);
            self.fill_ellipse(TEXT, cx - 4.0, cy - 4.0, 8.0, 8.0);
        }
    }

    /// The same between both faces, with the levels under it, where there's time to look.
    fn face_off(&mut self, enemy: i64, strong: &Strong, x: f32, y: f32, width: f32) {
        self.round_rect(RAISED, x, y, width, BARS_H, 6.0);
        self.draw_icon(Icon::Champion(0), x + 10.0, y + 14.0, 36.0, 4.0, false);
        self.draw_icon(Icon::Champion(enemy), x + width - 46.0, y + 14.0, 36.0, 4.0, false);
        let (left, wide) = (x + 62.0, width - 124.0);
        self.curve(strong, left, y + 7.0, wide, 38.0);
        let font = self.p.font(11.5 * self.s, false);
        for l in power::TICKS { self.text_c(DIM, font, left + (l - 1.0) / 17.0 * wide, y + 54.0, &format!("{l}")) }
    }

    /// A shape through these points: filled, or drawn along them `width` pixels wide.
    fn shape(&self, color: u32, points: &[(f32, f32)], width: Option<f32>) {
        let mut raw: *mut c_void = std::ptr::null_mut();
        // SAFETY: a new path or a failure; freed by GpPath.
        if unsafe { GdipCreatePath(0, &mut raw) } != 0 || raw.is_null() { return }
        let (path, z) = (GpPath(raw), self.s);
        // SAFETY: the path is live.
        for w in points.windows(2) { unsafe { GdipAddPathLine(path.0, w[0].0 * z, w[0].1 * z, w[1].0 * z, w[1].1 * z); } }
        match width {
            None => if let Some(b) = self.brush(color) { /* SAFETY: live graphics, brush and path. */ unsafe { GdipFillPath(self.g, b.0, path.0); } }
            Some(width) => {
                let mut raw: *mut c_void = std::ptr::null_mut();
                // SAFETY: a new pen or a failure; freed by GpPen, after its last use with a live graphics and path.
                if unsafe { GdipCreatePen1(color, width, UNIT_PIXEL, &mut raw) } != 0 || raw.is_null() { return }
                let pen = GpPen(raw);
                unsafe { GdipDrawPath(self.g, pen.0, path.0); }
            }
        }
    }

    // ---- primitives (logical mockup coordinates; scaled by self.s here) ----

    fn brush(&self, color: u32) -> Option<GpBrush> {
        let mut raw: *mut c_void = std::ptr::null_mut();
        // SAFETY: GdipCreateSolidFill returns a new brush or fails; freed by GpBrush.
        let st = unsafe { GdipCreateSolidFill(color, &mut raw) };
        (st == 0 && !raw.is_null()).then_some(GpBrush(raw))
    }

    fn fill_rect(&self, color: u32, x: f32, y: f32, w: f32, h: f32) {
        if w <= 0.0 || h <= 0.0 { return; }
        if let Some(b) = self.brush(color) {
            let z = self.s;
            // SAFETY: live graphics and brush; GDI+ clips to the target bitmap.
            unsafe { GdipFillRectangle(self.g, b.0, x * z, y * z, w * z, h * z); }
        }
    }

    fn round_path(&self, x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<GpPath> {
        let mut raw: *mut c_void = std::ptr::null_mut();
        // SAFETY: creates a new GpPath or fails; owned by GpPath.
        if unsafe { GdipCreatePath(0, &mut raw) } != 0 || raw.is_null() { return None; }
        let path = GpPath(raw);
        let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
        // SAFETY: path is live and the coordinates are finite; arcs close into one rounded rectangle.
        unsafe {
            if r < 0.01 {
                GdipAddPathRectangle(path.0, x, y, w, h);
            } else {
                let d = 2.0 * r;
                GdipAddPathArc(path.0, x, y, d, d, 180.0, 90.0);
                GdipAddPathArc(path.0, x + w - d, y, d, d, 270.0, 90.0);
                GdipAddPathArc(path.0, x + w - d, y + h - d, d, d, 0.0, 90.0);
                GdipAddPathArc(path.0, x, y + h - d, d, d, 90.0, 90.0);
                GdipClosePathFigure(path.0);
            }
        }
        Some(path)
    }

    fn round_rect(&self, color: u32, x: f32, y: f32, w: f32, h: f32, r: f32) {
        if w <= 0.0 || h <= 0.0 { return; }
        let z = self.s;
        let Some(path) = self.round_path(x * z, y * z, w * z, h * z, r * z) else { return; };
        if let Some(b) = self.brush(color) {
            // SAFETY: live graphics, brush and path.
            unsafe { GdipFillPath(self.g, b.0, path.0); }
        }
    }

    fn fill_ellipse(&self, color: u32, x: f32, y: f32, w: f32, h: f32) {
        if w <= 0.0 || h <= 0.0 { return; }
        if let Some(b) = self.brush(color) {
            let z = self.s;
            // SAFETY: live graphics and brush.
            unsafe { GdipFillEllipse(self.g, b.0, x * z, y * z, w * z, h * z); }
        }
    }

    fn ring(&self, color: u32, cx: f32, cy: f32, r: f32, width: f32) {
        if width <= 0.0 || r <= 0.0 { return; }
        let z = self.s;
        let mut raw: *mut c_void = std::ptr::null_mut();
        // SAFETY: creates a pen in pixel units or fails; freed by GpPen.
        if unsafe { GdipCreatePen1(color, width * z, UNIT_PIXEL, &mut raw) } != 0 || raw.is_null() { return; }
        let pen = GpPen(raw);
        // SAFETY: live graphics and pen; draws the circle around (cx, cy).
        unsafe { GdipDrawEllipse(self.g, pen.0, (cx - r) * z, (cy - r) * z, 2.0 * r * z, 2.0 * r * z); }
    }

    fn clip_round_px(&self, x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<GpPath> {
        let p = self.round_path(x, y, w, h, r)?;
        // SAFETY: live graphics and path; path stays alive in the guard until end_clip.
        unsafe { GdipSetClipPath(self.g, p.0, 0); }
        Some(p)
    }

    fn clip_ellipse_px(&self, x: f32, y: f32, w: f32, h: f32) -> Option<GpPath> {
        let mut raw: *mut c_void = std::ptr::null_mut();
        // SAFETY: creates a new path or fails; freed by GpPath.
        if unsafe { GdipCreatePath(0, &mut raw) } != 0 || raw.is_null() { return None; }
        let p = GpPath(raw);
        // SAFETY: live path and graphics; ellipse stays alive in the guard until end_clip.
        unsafe {
            GdipAddPathEllipse(p.0, x, y, w, h);
            GdipSetClipPath(self.g, p.0, 0);
        }
        Some(p)
    }

    fn clip_round(&self, x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<GpPath> {
        let z = self.s;
        self.clip_round_px(x * z, y * z, w * z, h * z, r * z)
    }

    fn end_clip(&self, guard: Option<GpPath>) {
        // SAFETY: ends the clip set by clip_*; the guard is dropped afterwards.
        unsafe { GdipResetClip(self.g); }
        drop(guard);
    }

    fn draw_bitmap(&self, bmp: *mut c_void, ix: i32, iy: i32, px: i32) {
        // SAFETY: live graphics and bitmap; same-size source and destination; no attributes.
        unsafe { GdipDrawImageRectRectI(self.g, bmp, ix, iy, px, px, 0, 0, px, px, UNIT_PIXEL, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()); }
    }

    fn draw_bitmap_matrix(&self, bmp: *mut c_void, ix: i32, iy: i32, px: i32, matrix: &ColorMatrix) -> bool {
        let mut raw: *mut c_void = std::ptr::null_mut();
        // SAFETY: creates image attributes or fails; freed by GpAttrs.
        if unsafe { GdipCreateImageAttributes(&mut raw) } != 0 || raw.is_null() { return false; }
        let attrs = GpAttrs(raw);
        // SAFETY: live attributes, valid 5x5 matrix, ColorAdjustTypeDefault = 0, flags 0.
        if unsafe { GdipSetImageAttributesColorMatrix(attrs.0, 0, 1, matrix, std::ptr::null(), 0) } != 0 { return false; }
        // SAFETY: live graphics, bitmap and attributes; same-size draw.
        unsafe { GdipDrawImageRectRectI(self.g, bmp, ix, iy, px, px, 0, 0, px, px, UNIT_PIXEL, attrs.0, std::ptr::null_mut(), std::ptr::null_mut()); }
        true
    }

    // ---- icons and text ----

    fn draw_icon(&mut self, icon: Icon, x: f32, y: f32, size: f32, radius: f32, circle: bool) {
        let z = self.s;
        let px = (size * z).round().max(1.0) as i32;
        let ix = (x * z).round() as i32;
        let iy = (y * z).round() as i32;
        let bytes = self.icons;
        let bmp = self.p.icon(icon, px, bytes);
        match bmp {
            Some(b) => {
                let clip = if circle {
                    self.clip_ellipse_px(ix as f32, iy as f32, px as f32, px as f32)
                } else {
                    self.clip_round_px(ix as f32, iy as f32, px as f32, px as f32, radius * z)
                };
                self.draw_bitmap(b, ix, iy, px);
                self.end_clip(clip);
            }
            None => {
                if circle {
                    self.fill_ellipse(RAISED, x, y, size, size);
                } else {
                    self.round_rect(RAISED, x, y, size, size, radius);
                }
                if let Icon::Ability(_, key) = icon {
                    let font = self.p.font(size * 0.5 * z, true);
                    if !font.is_null() {
                        let s = key.to_string();
                        self.text_c(TEXT, font, x + size / 2.0, y + size / 2.0, &s);
                    }
                }
            }
        }
    }

    fn text_bbox(&self, font: *mut c_void, text: &str) -> (f32, f32, f32, f32) {
        if font.is_null() || text.is_empty() { return (0.0, 0.0, 0.0, 0.0); }
        let w: Vec<u16> = text.encode_utf16().collect();
        let layout = RectF { x: 0.0, y: 0.0, width: 100000.0, height: 100000.0 };
        let mut bounds = RectF { x: 0.0, y: 0.0, width: 0.0, height: 0.0 };
        let mut fitted = 0i32;
        let format = self.p.format.0;
        // SAFETY: live graphics/font/format; w and layout outlive the call; bounds is a valid out-pointer.
        unsafe { GdipMeasureString(self.g, w.as_ptr(), w.len() as i32, font, &layout, format, &mut bounds, &mut fitted, std::ptr::null_mut()); }
        (bounds.x, bounds.y, bounds.width, bounds.height)
    }

    fn text_w(&self, font: *mut c_void, text: &str) -> f32 { self.text_bbox(font, text).2 / self.s }

    fn text(&self, color: u32, font: *mut c_void, left: f32, cy: f32, text: &str) {
        if font.is_null() || text.is_empty() { return; }
        let z = self.s;
        let (bx, by, bw, bh) = self.text_bbox(font, text);
        if bw <= 0.0 || bh <= 0.0 { return; }
        let w: Vec<u16> = text.encode_utf16().collect();
        let layout = RectF { x: left * z - bx, y: cy * z - bh / 2.0 - by, width: 100000.0, height: 100000.0 };
        let Some(brush) = self.brush(color) else { return; };
        let format = self.p.format.0;
        // SAFETY: live graphics/font/format/brush; w and layout outlive the call; NoWrap means it cannot reflow.
        unsafe { GdipDrawString(self.g, w.as_ptr(), w.len() as i32, font, &layout, format, brush.0); }
    }

    fn text_r(&self, color: u32, font: *mut c_void, right: f32, cy: f32, text: &str) {
        let w = self.text_w(font, text);
        self.text(color, font, right - w, cy, text);
    }

    fn text_c(&self, color: u32, font: *mut c_void, cx: f32, cy: f32, text: &str) {
        let w = self.text_w(font, text);
        self.text(color, font, cx - w / 2.0, cy, text);
    }

    fn fit(&self, font: *mut c_void, text: &str, max_w: f32) -> String {
        if font.is_null() || max_w <= 0.0 { return String::new(); }
        if self.text_w(font, text) <= max_w { return text.to_string(); }
        if self.text_w(font, "…") > max_w { return String::new(); }
        let chars: Vec<char> = text.chars().collect();
        let (mut lo, mut hi) = (0usize, chars.len());
        while lo < hi {
            let mid = (lo + hi + 1) / 2;
            let mut s: String = chars[..mid].iter().collect();
            s.push('…');
            if self.text_w(font, &s) <= max_w { lo = mid; } else { hi = mid - 1; }
        }
        let mut s: String = chars[..lo].iter().collect();
        if s.ends_with(' ') { s.pop(); }
        s.push('…');
        s
    }

    // ---- pieces of the panel ----

    fn cues(&mut self, enemy: i64, cues: &[Cue], x: f32, y: f32) {
        for (i, cue) in cues.iter().take(2).enumerate() {
            let row = y + i as f32 * (CUE_H + CUE_GAP);
            let cy = row + CUE_H / 2.0;
            self.draw_icon(Icon::Ability(enemy, cue.key), x, row, 24.0, 4.0, false);
            let (word, color) = match cue.act { Act::In => ("Go in", GOOD), Act::Out => ("Leave", HARD) };
            let act_font = self.p.font(18.0 * self.s, true);
            let act_w = self.text_w(act_font, word);
            let right = x + CONTENT_W;
            self.text_r(color, act_font, right, cy, word);
            let when = cue_text(cue);
            let font = self.p.font(16.0 * self.s, false);
            let max_w = (right - act_w - 8.0) - (x + 24.0 + 8.0);
            let shown = self.fit(font, &when, max_w);
            self.text(TEXT, font, x + 24.0 + 8.0, cy, &shown);
        }
    }

    fn foes(&mut self, foes: &[(i64, Option<char>)], x: f32, y: f32) {
        let n = foes.len().min(5);
        if n == 0 { return; }
        let span = CONTENT_W - 6.0;
        let step = if n > 1 { (span - 38.0) / (n as f32 - 1.0) } else { 0.0 };
        for (i, (id, key)) in foes.iter().take(5).enumerate() {
            let fx = x + i as f32 * step;
            self.draw_icon(Icon::Champion(*id), fx, y, 38.0, 4.0, false);
            if let Some(k) = key {
                let cx = fx + 38.0 - 20.0 + 5.0;
                let cy = y + 38.0 - 20.0 + 6.0;
                self.round_rect(GROUND, cx - 2.0, cy - 2.0, 24.0, 24.0, 6.0);
                self.round_rect(HARD, cx, cy, 20.0, 20.0, 4.0);
                let font = self.p.font(14.0 * self.s, true);
                if !font.is_null() {
                    let s = k.to_string();
                    self.text_c(INK, font, cx + 10.0, cy + 10.0, &s);
                }
            }
        }
    }

    /// The buy row; returns its height (border line + padding + content).
    fn buy(&mut self, next: &Next, x: f32, y: f32) -> f32 {
        self.fill_rect(RAISED, x, y, CONTENT_W, BUY_LINE);
        let top = y + BUY_LINE + BUY_PAD;
        match next {
            Next::Prices(v) => {
                if !v.is_empty() {
                    let items: Vec<(i64, i64)> = v.iter().copied().take(3).collect();
                    let n = items.len();
                    let font = self.p.font(16.0 * self.s, true);
                    let mut texts: Vec<String> = items.iter().map(|&(_, p)| gold(p)).collect();
                    let mut widths: Vec<f32> = texts.iter().map(|t| self.text_w(font, t)).collect();
                    let sum_w: f32 = widths.iter().sum();
                    let icon = 30.0;
                    let inner = 4.0;
                    let gaps = (n as f32 - 1.0).max(0.0);
                    let mut gap = 9.0;
                    let base_w = icon * n as f32 + inner * n as f32;
                    let avail = CONTENT_W - base_w - gaps * gap;
                    if sum_w > avail {
                        if gaps > 0.0 { gap = 4.0; }
                        let avail = CONTENT_W - base_w - gaps * gap;
                        if sum_w > avail {
                            let share = (avail / n as f32).max(0.0);
                            for (i, t) in texts.iter_mut().enumerate() {
                                *t = self.fit(font, t, share);
                                widths[i] = self.text_w(font, t);
                            }
                        }
                    }
                    let cy = top + BUY_PRICES_H / 2.0;
                    let mut cx = x;
                    for (i, &(id, _)) in items.iter().enumerate() {
                        self.draw_icon(Icon::Item(id), cx, top, icon, 4.0, false);
                        let tx = cx + icon + inner;
                        self.text(TEXT, font, tx, cy, &texts[i]);
                        cx = tx + widths[i] + gap;
                    }
                }
            }
            Next::Saving { item, cost, gold: have, part } => {
                let full = *cost <= 0 || *have >= *cost;
                let frac = if *cost > 0 { (*have as f32 / *cost as f32).clamp(0.0, 1.0) } else { 1.0 };
                let cy = top + BUY_SAVING_H / 2.0;
                self.saving_icon(*item, x, top, frac, full);
                let font = self.p.font(16.0 * self.s, true);
                let part_x = if let Some((pid, price)) = part {
                    let text = gold(*price);
                    let tw = self.text_w(font, &text);
                    let px = x + CONTENT_W - (30.0 + 5.0 + tw);
                    self.draw_icon(Icon::Item(*pid), px, cy - 15.0, 30.0, 4.0, false);
                    self.text(GOOD, font, px + 35.0, cy, &text);
                    px
                } else {
                    x + CONTENT_W
                };
                let text_left = x + 40.0 + 9.0;
                let max_w = (part_x - 8.0 - text_left).max(0.0);
                let (label, color) = if full { (gold(*cost), GOOD) } else { (format!("{} more", gold((*cost - *have).max(0))), TEXT) };
                let shown = self.fit(font, &label, max_w);
                self.text(color, font, text_left, cy, &shown);
            }
        }
        buy_h(next)
    }

    fn saving_icon(&mut self, item: i64, x: f32, y: f32, frac: f32, full: bool) {
        let z = self.s;
        if full {
            // box-shadow 0 0 0 3px good with border-radius 4 (outer radius 7)
            self.round_rect(GOOD, x - 3.0, y - 3.0, 46.0, 46.0, 7.0);
        }
        let px = (40.0 * z).round().max(1.0) as i32;
        let ix = (x * z).round() as i32;
        let iy = (y * z).round() as i32;
        let bytes = self.icons;
        let bmp = self.p.icon(Icon::Item(item), px, bytes);
        let r = 4.0 * z;
        match bmp {
            Some(b) => {
                let clip = self.clip_round_px(ix as f32, iy as f32, px as f32, px as f32, r);
                if full || frac >= 0.999 {
                    self.draw_bitmap(b, ix, iy, px);
                } else {
                    self.draw_bitmap_matrix(b, ix, iy, px, &GRAY_MATRIX);
                    if frac > 0.001 {
                        let cut = (px as f32 * (1.0 - frac)).round() as i32;
                        let fill_h = px - cut;
                        if fill_h > 0 {
                            // SAFETY: intersects the rounded clip with the filled bottom part.
                            unsafe { GdipSetClipRect(self.g, ix as f32, (iy + cut) as f32, px as f32, fill_h as f32, 1); }
                            self.draw_bitmap(b, ix, iy, px);
                        }
                    }
                }
                self.end_clip(clip);
            }
            None => {
                if full || frac >= 0.999 {
                    self.round_rect(RAISED, x, y, 40.0, 40.0, 4.0);
                } else {
                    self.round_rect(RAISED_DARK, x, y, 40.0, 40.0, 4.0);
                    if frac > 0.001 {
                        let clip = self.clip_round_px(ix as f32, iy as f32, px as f32, px as f32, r);
                        let cut = (px as f32 * (1.0 - frac)).round() as i32;
                        // SAFETY: intersects the rounded clip with the filled bottom part.
                        unsafe { GdipSetClipRect(self.g, ix as f32, (iy + cut) as f32, px as f32, (px - cut) as f32, 1); }
                        self.round_rect(RAISED, x, y, 40.0, 40.0, 4.0);
                        self.end_clip(clip);
                    }
                }
            }
        }
    }

    /// Up to three later items: icon, price, why, and the faces it helps against. Returns its height.
    fn rest(&mut self, later: &[Later], x: f32, y: f32) -> f32 {
        let total_h = rest_h(later);
        let col_w = (CONTENT_W - 2.0 * REST_COL_GAP) / 3.0;
        for (i, l) in later.iter().take(3).enumerate() {
            let cx = x + i as f32 * (col_w + REST_COL_GAP) + col_w / 2.0;
            self.draw_icon(Icon::Item(l.item), cx - REST_ICON / 2.0, y, REST_ICON, 4.0, false);
            let mut cy = y + REST_ICON + REST_GAP;
            let font = self.p.font(15.0 * self.s, true);
            if !font.is_null() {
                let t = self.fit(font, &gold(l.cost), col_w);
                self.text_c(TEXT, font, cx, cy + REST_PRICE_H / 2.0, &t);
            }
            cy += REST_PRICE_H;
            if !l.why.is_empty() {
                cy += REST_GAP;
                let font = self.p.font(13.5 * self.s, false);
                if !font.is_null() {
                    let t = self.fit(font, l.why, col_w);
                    self.text_c(DIM, font, cx, cy + REST_SMALL_H / 2.0, &t);
                }
                cy += REST_SMALL_H;
                if !l.against.is_empty() {
                    cy += REST_GAP;
                    let n = l.against.len().min(3) as f32;
                    let fw = n * 18.0 + (n - 1.0) * 3.0;
                    let mut fx = cx - fw / 2.0;
                    for &id in l.against.iter().take(3) {
                        self.draw_icon(Icon::Champion(id), fx, cy, 18.0, 0.0, true);
                        fx += 18.0 + 3.0;
                    }
                }
            }
        }
        total_h
    }

    fn skills(&mut self, label: &str, keys: &[char], x: f32, y: f32) {
        let n = keys.len() as f32;
        let caps_w = if keys.is_empty() { 0.0 } else { n * 24.0 + (n - 1.0) * 5.0 };
        let caps_x = x + CONTENT_W - caps_w;
        let font = self.p.font(15.0 * self.s, false);
        if !font.is_null() {
            let max_w = (caps_x - 5.0 - x).max(0.0);
            let t = self.fit(font, label, max_w);
            self.text(DIM, font, x, y + 12.0, &t);
        }
        let mut cx = caps_x;
        for (i, &k) in keys.iter().enumerate() {
            let (bg, fg) = if i == 0 { (ACCENT, INK) } else { (RAISED, DIM) };
            self.round_rect(bg, cx, y, 24.0, 24.0, 4.0);
            let font = self.p.font(15.0 * self.s, true);
            if !font.is_null() {
                let s = k.to_string();
                self.text_c(fg, font, cx + 12.0, y + 12.0, &s);
            }
            cx += 24.0 + 5.0;
        }
    }

    // ---- lane scenes ----

    fn scene(&mut self, enemy: i64, cue: &Cue, x: f32, y: f32, width: f32, t: Option<f32>) {
        self.round_rect(RAISED, x, y, width, SCENE_H, 6.0);
        let p = match t {
            Some(secs) => (secs / scene::SECONDS).rem_euclid(1.0),
            None => scene::still(cue.scene),
        };
        let sx = x + (width - scene::WIDTH) / 2.0;
        let clip = self.clip_round(x, y, width, SCENE_H, 6.0);
        self.stage(enemy, cue.scene, sx, y, p);
        self.end_clip(clip);
        // say row: ability icon, words, act word on the right
        let cy = y + SCENE_STAGE_H + 16.0;
        self.draw_icon(Icon::Ability(enemy, cue.key), x + 10.0, y + SCENE_STAGE_H + 4.0, 24.0, 4.0, false);
        let (word, color) = match cue.act { Act::In => ("Go in", GOOD), Act::Out => ("Leave", HARD) };
        let act_font = self.p.font(18.0 * self.s, true);
        let act_w = self.text_w(act_font, word);
        let right = x + width - 10.0;
        self.text_r(color, act_font, right, cy, word);
        let when = cue_text(cue);
        let font = self.p.font(15.0 * self.s, false);
        let text_left = x + 41.0;
        let max_w = (right - act_w - 7.0) - text_left;
        let shown = self.fit(font, &when, max_w);
        self.text(TEXT, font, text_left, cy, &shown);
    }

    fn stage(&mut self, enemy: i64, scene: Scene, ox: f32, oy: f32, p: f32) {
        for mark in scene::marks(scene, p) {
            match mark {
                Mark::Foe { x, y, ring, alpha } => {
                    let ring = (ring > 0.01).then_some((GOLD, (ring / 5.0).min(1.0), ring));
                    self.token_at(Icon::Champion(enemy), ox + x, oy + y, Some((HARD, 1.0)), ring, alpha);
                }
                Mark::Me { x, y, act, glow } => self.token_at(Icon::Champion(0), ox + x, oy + y, Some((if act == Act::In { GOOD } else { HARD }, glow)), None, 1.0),
                Mark::Hook { x, y, width, alpha } => self.hook(ox + x, oy + y, width, alpha),
                Mark::Dot { x, y, alpha } => self.dot(ox + x, oy + y, fade(HARD, alpha)),
                Mark::Meter { x, y, full } => self.meter(ox + x, oy + y, full),
            }
        }
    }

    fn token_at(&mut self, icon: Icon, cx: f32, cy: f32, border: Option<(u32, f32)>, ring: Option<(u32, f32, f32)>, alpha: f32) {
        let z = self.s;
        let (cxp, cyp) = (cx * z, cy * z);
        if let Some((color, a, spread)) = ring {
            let a = (a * alpha).clamp(0.0, 1.0);
            if spread > 0.02 && a > 0.004 {
                self.ring(fade(color, a), cx, cy, 22.0 + spread / 2.0, spread);
            }
        }
        let px = (38.0 * z).round().max(1.0) as i32;
        let ix = (cxp - px as f32 / 2.0).round() as i32;
        let iy = (cyp - px as f32 / 2.0).round() as i32;
        let bytes = self.icons;
        let bmp = self.p.icon(icon, px, bytes);
        match bmp {
            Some(b) => {
                let clip = self.clip_ellipse_px(ix as f32, iy as f32, px as f32, px as f32);
                if alpha >= 0.999 {
                    self.draw_bitmap(b, ix, iy, px);
                } else if alpha > 0.001 {
                    let mut m = IDENTITY_MATRIX;
                    m.m[3][3] = alpha;
                    self.draw_bitmap_matrix(b, ix, iy, px, &m);
                }
                self.end_clip(clip);
            }
            None => {
                self.fill_ellipse(fade(RAISED, alpha), cx - 19.0, cy - 19.0, 38.0, 38.0);
            }
        }
        if let Some((color, a)) = border {
            let a = (a * alpha).clamp(0.0, 1.0);
            if a > 0.004 { self.ring(fade(color, a), cx, cy, 20.5, 3.0); }
        }
    }

    fn dot(&self, cx: f32, cy: f32, color: u32) {
        self.fill_ellipse(color, cx - 5.5, cy - 5.5, 11.0, 11.0);
    }

    fn meter(&self, cx: f32, cy: f32, frac: f32) {
        let clip = self.clip_round(cx - 23.0, cy - 4.0, 46.0, 8.0, 4.0);
        self.fill_rect(GROUND, cx - 23.0, cy - 4.0, 46.0, 8.0);
        self.fill_rect(HARD, cx - 23.0, cy - 4.0, 46.0 * frac.clamp(0.0, 1.0), 8.0);
        self.end_clip(clip);
    }

    fn hook(&self, right: f32, cy: f32, width: f32, alpha: f32) {
        let color = fade(HARD, alpha);
        if width > 0.05 {
            self.round_rect(color, right - width, cy - 2.0, width, 4.0, 2.0);
        }
        // The hooked barb at the left end: an open "C" shape 9 x 12, 4 px thick.
        let bx = right - width - 3.0;
        let by = cy - 8.0;
        let z = self.s;
        let mut raw: *mut c_void = std::ptr::null_mut();
        // SAFETY: creates a new path or fails; freed by GpPath.
        if unsafe { GdipCreatePath(0, &mut raw) } != 0 || raw.is_null() { return; }
        let path = GpPath(raw);
        let r = 6.0;
        // SAFETY: path is live; finite coordinates; inner rectangle punches the opening with even-odd fill.
        unsafe {
            GdipAddPathArc(path.0, bx * z, by * z, 2.0 * r * z, 2.0 * r * z, 180.0, 90.0);
            GdipAddPathLine(path.0, (bx + r) * z, by * z, (bx + 9.0) * z, by * z);
            GdipAddPathLine(path.0, (bx + 9.0) * z, by * z, (bx + 9.0) * z, (by + 12.0) * z);
            GdipAddPathLine(path.0, (bx + 9.0) * z, (by + 12.0) * z, (bx + r) * z, (by + 12.0) * z);
            GdipAddPathArc(path.0, bx * z, by * z, 2.0 * r * z, 2.0 * r * z, 90.0, 90.0);
            GdipClosePathFigure(path.0);
            GdipAddPathRectangle(path.0, (bx + 4.0) * z, (by + 4.0) * z, 20.0 * z, 4.0 * z);
        }
        if let Some(b) = self.brush(color) {
            // SAFETY: live graphics, brush and path.
            unsafe { GdipFillPath(self.g, b.0, path.0); }
        }
    }
}

fn cue_text(cue: &Cue) -> String {
    if cue.when.chars().next().is_some_and(|c| c.is_ascii_lowercase()) { format!("{} {}", cue.key, cue.when) } else { cue.when.to_string() }
}

// ---------------------------------------------------------------------------------------------
// League window, placement and the Tab key
// ---------------------------------------------------------------------------------------------

/// League's game window, only while it is in front and not minimised.
pub fn game() -> Option<Game> {
    // Physical pixels on this thread: the exe has no DPI manifest, so Windows would otherwise
    // hand back scaled coordinates that do not match where UpdateLayeredWindow puts the panel.
    // SAFETY: sets a documented per-thread DPI awareness context; has no other effect.
    unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); }
    // SAFETY: all calls take simple value/out-pointers that outlive each call.
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd == 0 { return None; }
        let mut buf = [0u16; 64];
        let n = GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if n <= 0 { return None; }
        let class = String::from_utf16_lossy(&buf[..n as usize]);
        if class != "RiotWindowClass" || IsIconic(hwnd) != 0 { return None; }
        let mut rc = Rect { left: 0, top: 0, right: 0, bottom: 0 };
        if GetClientRect(hwnd, &mut rc) == 0 { return None; }
        let (w, h) = (rc.right - rc.left, rc.bottom - rc.top);
        if w <= 0 || h <= 0 { return None; }
        let mut pt = Point { x: 0, y: 0 };
        if ClientToScreen(hwnd, &mut pt) == 0 { return None; }
        Some(Game { rect: (pt.x, pt.y, pt.x + w, pt.y + h) })
    }
}

/// True while Tab is held. Reads the key's state only; no hook, and League still sees the key.
pub fn tab() -> bool {
    // SAFETY: GetAsyncKeyState just reads global key state and cannot fail the process.
    ((unsafe { GetAsyncKeyState(VK_TAB) } as u16) & 0x8000) != 0
}

impl Panel {
    pub fn new() -> Option<Panel> {
        // Physical pixels on this thread, for the same reason as in `game()`.
        // SAFETY: sets a documented per-thread DPI awareness context; has no other effect.
        unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); }
        // SAFETY: GetModuleHandleW(null) just returns this exe's module handle.
        let instance = unsafe { GetModuleHandleW(std::ptr::null()) };
        let class = wide("hexlite-panel");
        let title = wide("hexlite");
        let wc = WndClassEx {
            cb_size: size_of::<WndClassEx>() as u32,
            style: 0,
            wnd_proc: Some(DefWindowProcW),
            cls_extra: 0,
            wnd_extra: 0,
            instance,
            icon: 0,
            cursor: 0,
            background: 0,
            menu_name: std::ptr::null(),
            class_name: class.as_ptr(),
            icon_small: 0,
        };
        // SAFETY: class and title are NUL-terminated and outlive the calls; Windows copies them.
        // The window starts hidden; WS_EX_LAYERED + WS_EX_TRANSPARENT makes it click-through,
        // WS_EX_NOACTIVATE + WS_EX_TOOLWINDOW keeps focus and the taskbar away.
        unsafe {
            RegisterClassExW(&wc); // already registered on a second Panel is fine
            let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
            let hwnd = CreateWindowExW(ex, class.as_ptr(), title.as_ptr(), WS_POPUP, 0, 0, 1, 1, 0, 0, instance, std::ptr::null_mut());
            (hwnd != 0).then_some(Panel { hwnd, _thread: std::marker::PhantomData })
        }
    }

    /// Show `image` at physical screen position (x, y) without activating or taking clicks.
    pub fn show(&mut self, image: &Image, x: i32, y: i32) -> bool {
        let (w, h) = (image.width, image.height);
        if w <= 0 || h <= 0 || image.pixels.len() < (w as usize) * (h as usize) { return false; }
        let bmi = BitmapInfo {
            header: BitmapInfoHeader {
                size: size_of::<BitmapInfoHeader>() as u32, width: w, height: -h, planes: 1, bit_count: 32,
                compression: 0, size_image: 0, x_ppm: 0, y_ppm: 0, used: 0, important: 0,
            },
            colors: [0],
        };
        // SAFETY: every GDI handle made here is released below on every path; the DIB copy ends before return.
        unsafe {
            let screen = GetDC(0);
            if screen == 0 { return false; }
            let dc = CreateCompatibleDC(screen);
            let mut bits: *mut c_void = std::ptr::null_mut();
            let bitmap = if dc != 0 { CreateDIBSection(dc, &bmi, 0, &mut bits, 0, 0) } else { 0 };
            let mut ok = false;
            if dc != 0 && bitmap != 0 && !bits.is_null() {
                let old = SelectObject(dc, bitmap);
                std::ptr::copy_nonoverlapping(image.pixels.as_ptr(), bits.cast::<u32>(), (w as usize) * (h as usize));
                GdiFlush();
                let dst = Point { x, y };
                let size = Size { cx: w, cy: h };
                let src = Point { x: 0, y: 0 };
                let blend = BlendFunction { blend_op: 0, blend_flags: 0, source_constant_alpha: 255, alpha_format: 1 };
                ok = UpdateLayeredWindow(self.hwnd, screen, &dst, &size, dc, &src, 0, &blend, ULW_ALPHA) != 0;
                if old != 0 { SelectObject(dc, old); }
            }
            if bitmap != 0 { DeleteObject(bitmap); }
            if dc != 0 { DeleteDC(dc); }
            ReleaseDC(0, screen);
            if ok && IsWindowVisible(self.hwnd) == 0 { ShowWindow(self.hwnd, SW_SHOWNOACTIVATE); }
            ok
        }
    }

    pub fn hide(&mut self) {
        // SAFETY: self.hwnd is a live window created by Panel::new and alive until Panel::drop.
        unsafe { ShowWindow(self.hwnd, SW_HIDE); }
    }

    /// Handle waiting window messages; never blocks.
    pub fn pump(&mut self) {
        loop {
            let mut msg = Msg { hwnd: 0, message: 0, wparam: 0, lparam: 0, time: 0, pt: Point { x: 0, y: 0 }, private: 0 };
            // SAFETY: msg is a properly sized MSG; PM_REMOVE only removes queued messages.
            let got = unsafe { PeekMessageW(&mut msg, 0, 0, 0, PM_REMOVE) };
            if got == 0 { break; }
            // SAFETY: msg was filled by PeekMessageW; dispatch is the normal message loop step.
            unsafe {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}

impl Drop for Panel {
    fn drop(&mut self) {
        // SAFETY: hwnd is ours, live, and not destroyed anywhere else.
        unsafe { DestroyWindow(self.hwnd); }
    }
}

// ---------------------------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    const DARIUS: i64 = 122;
    const VI: i64 = 254;
    const AHRI: i64 = 103;
    const SORAKA: i64 = 16;
    const KAISA: i64 = 145;

    fn strong(now: Option<f32>) -> Option<Strong> { Some(Strong { curve: power::curve(power::power(266).unwrap(), power::power(DARIUS), -0.008), now }) }

    fn small() -> Frame {
        Frame { show: Show::Small, enemy: DARIUS, cues: crate::cards::card(DARIUS), strong: strong(Some(3.5)), foes: vec![], next: Some(Next::Saving { item: 3153, cost: 3200, gold: 400, part: None }), later: vec![], skills: None }
    }
    fn small_gold() -> Frame {
        Frame { next: Some(Next::Saving { item: 3153, cost: 3200, gold: 1400, part: Some((3047, 1200)) }), ..small() }
    }
    fn small_full_gold() -> Frame {
        Frame { next: Some(Next::Saving { item: 3153, cost: 3200, gold: 3200, part: None }), ..small() }
    }
    fn prices() -> Frame {
        Frame { next: Some(Next::Prices(vec![(3133, 1050), (3071, 3000), (3047, 1200)])), ..small() }
    }
    fn team() -> Frame {
        Frame { show: Show::Small, enemy: DARIUS, cues: &[], strong: strong(Some(12.0)), foes: vec![(DARIUS, Some('E')), (VI, Some('R')), (AHRI, Some('E')), (KAISA, Some('W')), (SORAKA, Some('R'))], next: Some(Next::Saving { item: 6333, cost: 3100, gold: 900, part: None }), later: vec![], skills: None }
    }
    fn no_card() -> Frame {
        Frame { show: Show::Small, enemy: 9999, cues: &[], strong: None, foes: vec![], next: Some(Next::Saving { item: 3153, cost: 3200, gold: 700, part: None }), later: vec![], skills: None }
    }
    fn full() -> Frame {
        Frame {
            show: Show::Full, enemy: DARIUS, cues: crate::cards::card(DARIUS), strong: strong(Some(3.5)), foes: vec![],
            next: Some(Next::Saving { item: 3153, cost: 3200, gold: 800, part: None }),
            later: vec![
                Later { item: 6333, cost: 3100, why: "Less healing", against: vec![SORAKA, AHRI] },
                Later { item: 3047, cost: 1200, why: "Weakens", against: vec![DARIUS, VI] },
                Later { item: 3036, cost: 3000, why: "", against: vec![] },
            ],
            skills: Some(("Max first", vec!['Q', 'E', 'W'])),
        }
    }
    fn full_gold() -> Frame {
        Frame {
            next: Some(Next::Saving { item: 3153, cost: 3200, gold: 1400, part: Some((3047, 1200)) }),
            skills: Some(("Next levels", vec!['Q', 'Q', 'R', 'Q', 'E'])),
            ..full()
        }
    }
    fn loading() -> Frame {
        Frame { show: Show::Loading, enemy: DARIUS, cues: crate::cards::card(DARIUS), strong: strong(None), foes: vec![], next: None, later: vec![], skills: None }
    }
    const LONG_CUES: [Cue; 2] = [
        Cue { key: 'Q', when: "Q misses everything in the whole lane", act: Act::In, scene: Scene::Hook, why: "", icon: "", back: 0, stops: false },
        Cue { key: 'E', when: "3 long stacks of bleeding", act: Act::Out, scene: Scene::Stack(3), why: "", icon: "", back: 0, stops: false },
    ];
    fn long_text() -> Frame {
        Frame {
            show: Show::Full, enemy: DARIUS, cues: &LONG_CUES, strong: strong(Some(3.5)), foes: vec![],
            next: Some(Next::Saving { item: 3153, cost: 3200, gold: 900, part: Some((3047, 1200)) }),
            later: vec![
                Later { item: 6333, cost: 3100, why: "Less healing on the whole enemy team", against: vec![SORAKA, AHRI, VI] },
                Later { item: 3047, cost: 1200, why: "Weakens", against: vec![DARIUS] },
                Later { item: 3036, cost: 12500, why: "", against: vec![] },
            ],
            skills: Some(("Next levels", vec!['Q', 'W', 'E', 'R', 'Q'])),
        }
    }

    fn no_icons(_: Icon) -> Option<Vec<u8>> { None }

    /// The window test and the handle-count test must not overlap: a window is a USER object.
    static WINDOW_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn local_icon_closure() -> impl Fn(Icon) -> Option<Vec<u8>> {
        let home = crate::statics::dir();
        let statics = crate::statics::Statics::saved(&home);
        let version = statics.as_ref().map(|s| s.version.clone())
            .or_else(|| std::fs::read_to_string(home.join("patch.txt")).ok())
            .map(|v| v.trim().to_string()).filter(|v| !v.is_empty()).unwrap_or_else(|| "16.24.1".to_string());
        let dir = home.join("icons");
        move |icon: Icon| -> Option<Vec<u8>> {
            let path = match icon {
                Icon::Champion(id) => {
                    let id = if id == 0 { 266 } else { id }; // the mockup's own champion is Aatrox
                    if let Some(s) = &statics { s.champion_icon(id)? }
                    else {
                        let name = match id { 266 => "Aatrox", 122 => "Darius", 103 => "Ahri", 254 => "Vi", 16 => "Soraka", 145 => "Kaisa", _ => return None };
                        format!("cdn/{version}/img/champion/{name}.png")
                    }
                }
                Icon::Item(id) => format!("cdn/{version}/img/item/{id}.png"),
                Icon::Ability(id, key) => crate::cards::icon(&version, id, key)?,
            };
            std::fs::read(dir.join(path.replace(['/', '\\', ':'], "_"))).ok()
        }
    }

    #[test]
    fn sizes_for_every_kind_of_frame() {
        assert_eq!(size(&small(), 1.0), (259, 173));
        assert_eq!(size(&small_gold(), 1.0), (259, 173));
        assert_eq!(size(&prices(), 1.0), (259, 163));
        assert_eq!(size(&team(), 1.0), (259, 162));
        assert_eq!(size(&no_card(), 1.0), (259, 71));
        assert_eq!(size(&full(), 1.0), (259, 455));
        assert_eq!(size(&full_gold(), 1.0), (259, 455));
        assert_eq!(size(&long_text(), 1.0), (259, 455));
        assert_eq!(size(&loading(), 1.0), (440, 208));
        let mut one = loading();
        one.cues = &one.cues[..1];
        assert_eq!(size(&one, 1.0), (440, 208));
        one.cues = &[];
        assert_eq!(size(&one, 1.0), (440, 40));
        // Everything scales with one factor.
        for frame in [small(), full(), loading()] {
            let (w, h) = size(&frame, 1.0);
            let big = size(&frame, 1.41);
            assert!((big.0 as f32 - w as f32 * 1.41).abs() <= 1.0 && (big.1 as f32 - h as f32 * 1.41).abs() <= 1.0, "{big:?}");
            assert!(size(&frame, -1.0).0 > 0, "bad scale falls back to 1");
        }
    }

    #[test]
    fn scale_is_one_at_the_mockup() {
        assert_eq!(scale(768, 1.0), 1.0);
        assert!((scale(1080, 1.0) - 1.40625).abs() < 1e-6);
        assert!((scale(1440, 1.0) - 1.875).abs() < 1e-6);
        assert!((scale(768, 1.2) - 1.2).abs() < 1e-6);
        assert!(scale(0, 0.0) > 0.0 && scale(-5, -2.0) > 0.0);
    }

    #[test]
    fn place_stays_inside_the_game_and_above_the_minimap() {
        for (gw, gh) in [(1366, 768), (1920, 1080), (2560, 1440)] {
            let sc = scale(gh, 1.0);
            let game_rect = (0, 0, gw, gh);
            for frame in [small(), full(), loading()] {
                let sz = size(&frame, sc);
                let (w, h) = sz;
                for left in [false, true] {
                    let (x, y) = place(frame.show, sz, game_rect, 1.0, left);
                    assert!(x >= 0 && y >= 0 && x + w <= gw && y + h <= gh, "{gw}x{gh} {w}x{h} at {x},{y} outside");
                    if frame.show == Show::Loading {
                        assert!((x + w / 2 - gw / 2).abs() <= 1 && (y + h / 2 - gh / 2).abs() <= 1, "Loading not centred");
                    } else {
                        if left { assert_eq!(x, 0); } else { assert_eq!(x + w, gw, "flush with the right edge"); }
                        let want_gap = (312.0 * gh as f32 / 768.0).round() as i32;
                        assert!((gh - (y + h) - want_gap).abs() <= 1, "{gw}x{gh}: bottom offset {}", gh - (y + h));
                        let minimap_top = gh as f32 - 259.0 * sc;
                        assert!((y + h) as f32 <= minimap_top + 0.01, "panel over the minimap at {gw}x{gh}");
                    }
                }
            }
            // A bigger minimap pushes the panel up rather than being covered.
            let frame = small();
            let sz = size(&frame, sc * 1.5);
            let (_, y) = place(frame.show, sz, game_rect, 1.5, false);
            assert!(y >= 0 && (y + sz.1) as f32 <= gh as f32 - 259.0 * sc * 1.5 + 0.01);
        }
        // Offset monitor / windowed game: coordinates follow the client rect.
        let game_rect = (300, 120, 300 + 1366, 120 + 768);
        let sz = size(&small(), 1.0);
        let (x, y) = place(Show::Small, sz, game_rect, 1.0, false);
        assert_eq!(x + sz.0, 300 + 1366);
        assert_eq!(y + sz.1, 120 + 768 - 312);
        let (x, y) = place(Show::Loading, size(&loading(), 1.0), game_rect, 1.0, false);
        assert!((x + 220 - (300 + 683)).abs() <= 1 && (y + 104 - (120 + 384)).abs() <= 1);
    }

    #[test]
    fn drawing_is_deterministic_opaque_and_premultiplied() {
        let Some(mut painter) = Painter::new() else { panic!("GDI+ did not start") };
        let icons = local_icon_closure();
        for (frame, t, sc) in [(small(), None, 1.0), (small_gold(), None, 1.41), (full(), None, 1.0), (full_gold(), None, 1.0), (loading(), Some(1.2), 1.0), (long_text(), None, 1.41), (team(), None, 1.0), (no_card(), None, 1.0)] {
            let a = painter.draw(&frame, sc, t, &icons);
            let b = painter.draw(&frame, sc, t, &icons);
            assert_eq!((a.width, a.height), size(&frame, sc));
            assert_eq!(a.pixels.len(), (a.width * a.height) as usize);
            assert!(a.pixels.iter().any(|&p| p >> 24 == 255), "no opaque pixels drawn");
            assert_eq!(a.pixels, b.pixels, "same frame drawn twice must be identical");
            for &p in &a.pixels {
                let alpha = p >> 24;
                assert!((p & 255) <= alpha && ((p >> 8) & 255) <= alpha && ((p >> 16) & 255) <= alpha, "not premultiplied: {p:08x}");
            }
        }
    }

    #[test]
    fn a_missing_icon_or_a_damaged_png_falls_back_to_the_placeholder() {
        let Some(mut a) = Painter::new() else { panic!("GDI+ did not start") };
        let Some(mut b) = Painter::new() else { panic!("GDI+ did not start") };
        let frame = full();
        let missing = a.draw(&frame, 1.0, None, &no_icons);
        let damaged = b.draw(&frame, 1.0, None, &|_| Some(vec![0x89, 0x50, 0x4E, 0x47, 0, 0, 0, 1, 2]));
        assert!(missing.pixels.iter().any(|&p| p >> 24 == 255));
        assert!(damaged.pixels.iter().any(|&p| p >> 24 == 255));
        assert_eq!(missing.pixels, damaged.pixels, "damaged bytes are treated like no icon");
        // An ability placeholder carries its key letter, so it differs from a plain square.
        let frame = small();
        let c = a.draw(&frame, 1.0, None, &no_icons);
        assert!(c.pixels.iter().any(|&p| p >> 24 == 255));
    }

    #[test]
    fn five_hundred_draws_do_not_leak_gdi_objects() {
        let _guard = WINDOW_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let Some(mut painter) = Painter::new() else { panic!("GDI+ did not start") };
        let icons = local_icon_closure();
        let frame = full();
        // At half size: the same objects for a quarter of the pixels, which are most of the work in a debug build.
        let _ = painter.draw(&frame, 0.5, None, &icons); // fill caches first
        // SAFETY: GetCurrentProcess returns a pseudo handle; GetGuiResources only reads its counts.
        let before = unsafe { GetGuiResources(GetCurrentProcess(), GR_GDIOBJECTS) };
        for _ in 0..500 {
            let img = painter.draw(&frame, 0.5, None, &icons);
            assert_eq!(img.pixels.len(), (img.width * img.height) as usize);
        }
        // SAFETY: same read-only query on our own process.
        let after = unsafe { GetGuiResources(GetCurrentProcess(), GR_GDIOBJECTS) };
        // USER object counts move with threads/windows other tests create in this process;
        // GDI handles are the ones drawing could leak: by the hundred, not the odd one from another test.
        assert!(after < before + 20, "{before} GDI objects before 500 draws, {after} after");
    }

    #[test]
    fn the_panel_window_is_hidden_click_through_and_leaves_focus_alone() {
        let _guard = WINDOW_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        // SAFETY: GetForegroundWindow only reads the foreground window handle.
        let before = unsafe { GetForegroundWindow() };
        let mut panel = Panel::new().expect("create the hidden panel window");
        // SAFETY: panel.hwnd is a live window; GetWindowLongW reads its style bits.
        let ex = unsafe { GetWindowLongW(panel.hwnd, GWL_EXSTYLE) } as u32;
        let want = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
        assert_eq!(ex & want, want, "extended styles: {ex:#x}");
        // SAFETY: read-only queries.
        let (fg, visible) = unsafe { (GetForegroundWindow(), IsWindowVisible(panel.hwnd)) };
        assert_eq!(fg, before, "creating the panel must not take focus");
        assert_eq!(visible, 0, "the panel starts hidden");
        // Really on the desktop, but far off every screen, so whoever runs this sees nothing.
        let image = Image { width: 40, height: 30, pixels: vec![0xFF0F1D30; 1200] };
        assert!(panel.show(&image, -32000, -32000));
        panel.pump();
        // SAFETY: read-only queries.
        assert_eq!(unsafe { (GetForegroundWindow(), IsWindowVisible(panel.hwnd)) }, (before, 1), "shown without taking focus");
        panel.hide();
        // SAFETY: a read-only query.
        assert_eq!(unsafe { IsWindowVisible(panel.hwnd) }, 0);
        drop(panel);
    }

    #[test]
    fn every_scene_draws_at_any_time() {
        const SCENES: [Cue; 8] = [
            Cue { key: 'Q', when: "hook", act: Act::In, scene: Scene::Hook, why: "", icon: "", back: 0, stops: false },
            Cue { key: 'W', when: "stack", act: Act::Out, scene: Scene::Stack(3), why: "", icon: "", back: 0, stops: false },
            Cue { key: 'E', when: "rush", act: Act::In, scene: Scene::Rush, why: "", icon: "", back: 0, stops: false },
            Cue { key: 'R', when: "ghost", act: Act::Out, scene: Scene::Ghost, why: "", icon: "", back: 0, stops: false },
            Cue { key: 'Q', when: "back", act: Act::In, scene: Scene::Back, why: "", icon: "", back: 0, stops: false },
            Cue { key: 'W', when: "stance", act: Act::In, scene: Scene::Stance, why: "", icon: "", back: 0, stops: false },
            Cue { key: 'E', when: "up", act: Act::Out, scene: Scene::Up, why: "", icon: "", back: 0, stops: false },
            Cue { key: 'R', when: "bar", act: Act::Out, scene: Scene::Bar(50), why: "", icon: "", back: 0, stops: false },
        ];
        let Some(mut painter) = Painter::new() else { panic!("GDI+ did not start") };
        let icons = local_icon_closure();
        for pair in SCENES.chunks(2) {
            let mut frame = full();
            frame.cues = pair;
            for t in [None, Some(0.0), Some(0.5), Some(1.2), Some(2.4), Some(3.6)] {
                let img = painter.draw(&frame, 1.0, t, &icons);
                assert!(img.pixels.iter().any(|&p| p >> 24 == 255));
                assert_eq!(img.pixels, painter.draw(&frame, 1.0, t, &icons).pixels, "scene {pair:?} at {t:?}");
                for &p in &img.pixels {
                    let a = p >> 24;
                    assert!((p & 255) <= a && ((p >> 8) & 255) <= a && ((p >> 16) & 255) <= a, "not premultiplied: {p:08x}");
                }
            }
        }
    }

    #[test]
    fn game_and_tab_only_read_state() {
        let _ = tab();
        // x.cmd keeps tests out of a running game, so League is not the foreground window here.
        assert!(game().is_none());
    }

    fn over(img: &Image, rgb: u32) -> Image {
        let (br, bg, bb) = (((rgb >> 16) & 255) as u32, ((rgb >> 8) & 255) as u32, (rgb & 255) as u32);
        let pixels = img.pixels.iter().map(|&p| {
            let a = p >> 24;
            let inv = 255 - a;
            let ch = |c: u32, back: u32| (c + (back * inv + 127) / 255).min(255);
            (0xFF << 24) | (ch((p >> 16) & 255, br) << 16) | (ch((p >> 8) & 255, bg) << 8) | ch(p & 255, bb)
        }).collect();
        Image { width: img.width, height: img.height, pixels }
    }

    #[test]
    fn pictures() {
        let dir = Path::new("target/x/panel");
        std::fs::create_dir_all(dir).expect("create target/x/panel");
        let Some(mut painter) = Painter::new() else { panic!("GDI+ did not start") };
        let icons = local_icon_closure();
        let cases: Vec<(&str, Frame, Option<f32>)> = vec![
            ("small", small(), None),
            ("small-gold", small_gold(), None),
            ("small-full-gold", small_full_gold(), None),
            ("team", team(), None),
            ("full", full(), None),
            ("full-gold", full_gold(), None),
            ("loading-0.0", loading(), Some(0.0)),
            ("loading-0.5", loading(), Some(0.5)),
            ("loading-1.2", loading(), Some(1.2)),
            ("loading-2.4", loading(), Some(2.4)),
            ("no-card", no_card(), None),
            ("long-text", long_text(), None),
        ];
        for sc in [1.0f32, 1.41f32] {
            let tag = if sc == 1.0 { "1.0" } else { "1.41" };
            for (name, frame, t) in &cases {
                let img = painter.draw(frame, sc, *t, &icons);
                let path = dir.join(format!("{name}-{tag}.png"));
                assert!(painter.save_png(&img, &path), "could not write {}", path.display());
                let green = over(&img, 0x3C5230);
                let gpath = dir.join(format!("{name}-{tag}-green.png"));
                assert!(painter.save_png(&green, &gpath), "could not write {}", gpath.display());
            }
        }
        // A rough cost per draw for the report; the panel only draws when its frame changes.
        let mut timing = String::new();
        for (name, frame) in [("small", small()), ("full", full()), ("loading", loading())] {
            let _ = painter.draw(&frame, 1.0, Some(0.0), &icons);
            let n = 40;
            let start = Instant::now();
            for _ in 0..n { let _ = painter.draw(&frame, 1.0, Some(0.0), &icons); }
            timing += &format!("{name} at 1.0: {:.2} ms/draw\n", start.elapsed().as_secs_f64() * 1000.0 / n as f64);
            let start = Instant::now();
            for _ in 0..n { let _ = painter.draw(&frame, 1.41, Some(0.0), &icons); }
            timing += &format!("{name} at 1.41: {:.2} ms/draw\n", start.elapsed().as_secs_f64() * 1000.0 / n as f64);
        }
        let _ = std::fs::write(dir.join("time.txt"), timing);
    }
}
