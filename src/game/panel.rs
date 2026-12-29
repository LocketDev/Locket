//! The marks over the game (F16): small click-through windows over League, drawn by GDI+ without the
//! GPU or Rune. They never take focus, never take a click, never play a sound and never hook.
//! Whichever of the window and the tray is running shows them. What they show and where is decided in `hud`.

use crate::hud::{Bit, Face, Op, Piece, Side, Under};
use crate::ui::looks;
use std::collections::HashMap;
use std::ffi::c_void;
#[cfg(test)]
use std::path::Path;

/// A picture a mark needs; the caller hands back the file's bytes, or `None` while it has none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pic { /** A champion's, by its key. */ Ability(i64, char), /** An item's icon. */ Item(i64), /** By its name in `riot`. */ Own(&'static str) }

/// Premultiplied BGRA pixels, top row first.
#[derive(Clone, Debug, PartialEq)]
pub struct Image { pub width: i32, pub height: i32, pub pixels: Vec<u32> }

struct Family { family: GpFontFamily, /** How high letters stand, for a size of 1. */ up: f32 }

/// League's own fonts by `statics::FONTS`: Beaufort, Spiegel SemiBold and Spiegel. The window's stand in for one that isn't here yet.
pub type Fonts = [Option<Vec<u8>>; 3];

pub struct Painter {
    fonts: HashMap<(i32, Face), GpFont>,
    /// Pictures at the size they're drawn.
    pics: HashMap<(Pic, i32), Small>,
    format: GpStringFormat,
    /// By `Face`.
    families: [Family; 3],
}

pub struct Panel {
    hwnd: isize,
    /// Window handles belong to the thread that made them; this stops Panel moving between threads.
    _thread: std::marker::PhantomData<*mut c_void>,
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
const GWL_EXSTYLE: i32 = -20;
const CS_DBLCLKS: u32 = 0x0008;
const SWP_NOSIZE: u32 = 0x0001;
const SWP_NOZORDER: u32 = 0x0004;
const SWP_NOACTIVATE: u32 = 0x0010;
const IDC_SIZEALL: usize = 32646;
const PM_REMOVE: u32 = 1;
const DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2: isize = -4;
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
    fn FindWindowW(class: *const u16, title: *const u16) -> isize;
    fn GetWindowTextW(hwnd: isize, buf: *mut u16, max: i32) -> i32;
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
    fn GetWindowLongW(hwnd: isize, index: i32) -> i32;
    fn SetWindowLongW(hwnd: isize, index: i32, new_long: i32) -> i32;
    fn SetWindowPos(hwnd: isize, after: isize, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
    fn GetWindowRect(hwnd: isize, rect: *mut Rect) -> i32;
    fn GetCursorPos(pt: *mut Point) -> i32;
    fn SetCapture(hwnd: isize) -> isize;
    fn ReleaseCapture() -> i32;
    fn LoadCursorW(instance: isize, name: usize) -> isize;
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
const PIXEL_FORMAT_RGB: i32 = 0x0002_1808;
const LOCK_READ: u32 = 1;
const TEXT_RENDER_ANTIALIAS: i32 = 4;
const COMPOSITING_SOURCE_OVER: i32 = 0;
const COMPOSITING_QUALITY_HIGH: i32 = 2;
const FLUSH_SYNC: i32 = 1;

#[repr(C)]
struct StartupInput { version: u32, debug_callback: *const c_void, suppress_bg: i32, suppress_ext: i32 }
#[repr(C)]
#[derive(Clone, Copy)]
struct RectF { x: f32, y: f32, width: f32, height: f32 }
#[repr(C)]
struct PointF { x: f32, y: f32 }
#[repr(C)]
struct BitmapData { width: u32, height: u32, stride: i32, format: i32, scan0: *mut u8, reserved: usize }
#[cfg(test)]
#[repr(C)]
struct Guid { data1: u32, data2: u16, data3: u16, data4: [u8; 8] }

#[cfg(test)]
// Windows' PNG encoder, {557CF406-1A04-11D3-9A73-0000F81EF32E}.
const PNG_ENCODER: Guid = Guid { data1: 0x557C_F406, data2: 0x1A04, data3: 0x11D3, data4: [0x9A, 0x73, 0x00, 0x00, 0xF8, 0x1E, 0xF3, 0x2E] };

#[link(name = "gdiplus")]
unsafe extern "system" {
    fn GdiplusStartup(token: *mut usize, input: *const StartupInput, output: *mut c_void) -> i32;
    fn GdipCreateBitmapFromScan0(width: i32, height: i32, stride: i32, format: i32, scan0: *mut u32, bitmap: *mut *mut c_void) -> i32;
    fn GdipCreateBitmapFromStream(stream: *mut c_void, bitmap: *mut *mut c_void) -> i32;
    fn GdipDisposeImage(image: *mut c_void) -> i32;
    fn GdipBitmapLockBits(bitmap: *mut c_void, rect: *const [i32; 4], flags: u32, format: i32, data: *mut BitmapData) -> i32;
    fn GdipBitmapUnlockBits(bitmap: *mut c_void, data: *mut BitmapData) -> i32;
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
    fn GdipFillEllipse(graphics: *mut c_void, brush: *mut c_void, x: f32, y: f32, width: f32, height: f32) -> i32;
    fn GdipCreatePen1(color: u32, width: f32, unit: i32, pen: *mut *mut c_void) -> i32;
    fn GdipDeletePen(pen: *mut c_void) -> i32;
    fn GdipSetPenLineCap197819(pen: *mut c_void, start: i32, end: i32, dash: i32) -> i32;
    fn GdipSetPenLineJoin(pen: *mut c_void, join: i32) -> i32;
    fn GdipDrawLines(graphics: *mut c_void, pen: *mut c_void, points: *const PointF, count: i32) -> i32;
    fn GdipFillPolygon(graphics: *mut c_void, brush: *mut c_void, points: *const PointF, count: i32, fill: i32) -> i32;
    fn GdipFillRectangle(graphics: *mut c_void, brush: *mut c_void, x: f32, y: f32, width: f32, height: f32) -> i32;
    fn GdipDrawImageRectRectI(graphics: *mut c_void, image: *mut c_void, dx: i32, dy: i32, dw: i32, dh: i32, sx: i32, sy: i32, sw: i32, sh: i32, unit: i32, attrs: *mut c_void, callback: *mut c_void, data: *mut c_void) -> i32;
    fn GdipCreateFontFamilyFromName(name: *const u16, collection: *mut c_void, family: *mut *mut c_void) -> i32;
    fn GdipNewPrivateFontCollection(collection: *mut *mut c_void) -> i32;
    fn GdipPrivateAddMemoryFont(collection: *mut c_void, memory: *const c_void, length: i32) -> i32;
    fn GdipGetCellAscent(family: *const c_void, style: i32, ascent: *mut u16) -> i32;
    fn GdipGetEmHeight(family: *const c_void, style: i32, em: *mut u16) -> i32;
    fn GdipDeleteFontFamily(family: *mut c_void) -> i32;
    fn GdipCreateFont(family: *const c_void, em_size: f32, style: i32, unit: i32, font: *mut *mut c_void) -> i32;
    fn GdipDeleteFont(font: *mut c_void) -> i32;
    fn GdipMeasureString(graphics: *mut c_void, text: *const u16, length: i32, font: *const c_void, layout: *const RectF, format: *const c_void, bounds: *mut RectF, fitted: *mut i32, lines: *mut i32) -> i32;
    fn GdipDrawString(graphics: *mut c_void, text: *const u16, length: i32, font: *const c_void, layout: *const RectF, format: *const c_void, brush: *const c_void) -> i32;
    fn GdipSetStringFormatFlags(format: *mut c_void, flags: i32) -> i32;
    fn GdipCloneStringFormat(format: *const c_void, cloned: *mut *mut c_void) -> i32;
    fn GdipDeleteStringFormat(format: *mut c_void) -> i32;
    fn GdipStringFormatGetGenericTypographic(format: *mut *mut c_void) -> i32;
    #[cfg(test)]
    fn GdipSaveImageToFile(image: *mut c_void, filename: *const u16, encoder: *const Guid, params: *mut c_void) -> i32;
}

// RAII wrappers so every GDI+ object is freed on every path, including early returns.

struct GpImage(*mut c_void);
impl Drop for GpImage { fn drop(&mut self) { if !self.0.is_null() { /* SAFETY: live GDI+ bitmap, disposed once. */ unsafe { GdipDisposeImage(self.0); } } } }
struct GpGraphics(*mut c_void);
impl Drop for GpGraphics { fn drop(&mut self) { if !self.0.is_null() { /* SAFETY: live GDI+ graphics context, deleted once. */ unsafe { GdipDeleteGraphics(self.0); } } } }
struct GpBrush(*mut c_void);
impl Drop for GpBrush { fn drop(&mut self) { if !self.0.is_null() { /* SAFETY: live GDI+ brush, deleted once. */ unsafe { GdipDeleteBrush(self.0); } } } }
struct GpPen(*mut c_void);
impl Drop for GpPen { fn drop(&mut self) { if !self.0.is_null() { /* SAFETY: live GDI+ pen, deleted once. */ unsafe { GdipDeletePen(self.0); } } } }
struct GpFont(*mut c_void);
impl Drop for GpFont { fn drop(&mut self) { if !self.0.is_null() { /* SAFETY: live GDI+ font, deleted once. */ unsafe { GdipDeleteFont(self.0); } } } }
struct GpFontFamily(*mut c_void);
impl Drop for GpFontFamily { fn drop(&mut self) { if !self.0.is_null() { /* SAFETY: live GDI+ font family, deleted once. */ unsafe { GdipDeleteFontFamily(self.0); } } } }
struct GpStringFormat(*mut c_void);
impl Drop for GpStringFormat { fn drop(&mut self) { if !self.0.is_null() { /* SAFETY: live cloned GDI+ format, deleted once. */ unsafe { GdipDeleteStringFormat(self.0); } } } }

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

// ---------------------------------------------------------------------------------------------
// Pictures
// ---------------------------------------------------------------------------------------------

/// A picture at the size it's drawn. The bitmap borrows the pixels, so it goes first.
struct Small { image: GpImage, _pixels: Vec<u32> }

/// All of `src`, `z` pixels wide and high.
fn small(src: *mut c_void, z: i32) -> Option<Small> {
    let (mut sw, mut sh, mut raw, mut gfx): (u32, u32, *mut c_void, *mut c_void) = (0, 0, std::ptr::null_mut(), std::ptr::null_mut());
    let mut pixels = vec![0u32; (z * z) as usize];
    // SAFETY: src is a live bitmap and the out-pointers are valid; the new bitmap borrows `pixels`, which stay where they are
    // on the heap and outlive it. Both new objects are owned by their wrappers.
    let image = unsafe {
        if GdipGetImageWidth(src, &mut sw) != 0 || GdipGetImageHeight(src, &mut sh) != 0 || sw == 0 || sh == 0 { return None }
        if GdipCreateBitmapFromScan0(z, z, z * 4, PIXEL_FORMAT_PARGB, pixels.as_mut_ptr(), &mut raw) != 0 || raw.is_null() { return None }
        let dst = GpImage(raw);
        if GdipGetImageGraphicsContext(dst.0, &mut gfx) != 0 || gfx.is_null() { return None }
        let gfx = GpGraphics(gfx);
        GdipSetInterpolationMode(gfx.0, INTERPOLATION_HIGH_QUALITY_BICUBIC);
        GdipSetPixelOffsetMode(gfx.0, PIXEL_OFFSET_HIGH_QUALITY);
        GdipDrawImageRectRectI(gfx.0, src, 0, 0, z, z, 0, 0, sw as i32, sh as i32, UNIT_PIXEL, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
        GdipFlush(gfx.0, FLUSH_SYNC);
        dst
    };
    Some(Small { image, _pixels: pixels })
}

/// GDI+ started once and never shut down, as Microsoft asks: the token stays for as long as Locket runs.
fn gdiplus() -> Option<usize> {
    static TOKEN: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
    *TOKEN.get_or_init(|| {
        let (mut token, input) = (0usize, StartupInput { version: 1, debug_callback: std::ptr::null(), suppress_bg: 0, suppress_ext: 0 });
        // SAFETY: input is the documented 1.0 startup struct; null output is allowed.
        (unsafe { GdiplusStartup(&mut token, &input, std::ptr::null_mut()) } == 0 && token != 0).then_some(token)
    })
}

/// The middle of a champion's art, `w` by `h`, as RGBA. Windows reads the JPEG, as the window's own library is built without.
pub fn art(jpeg: &[u8], w: i32, h: i32) -> Option<Vec<u8>> {
    gdiplus()?;
    let src = decode(jpeg)?;
    let (mut sw, mut sh) = (0u32, 0u32);
    // SAFETY: src is live and the out-pointers are valid.
    if unsafe { GdipGetImageWidth(src.0, &mut sw) } != 0 || unsafe { GdipGetImageHeight(src.0, &mut sh) } != 0 || sw < 100 || sh < 100 { return None }
    // Riot centres these on the champion, with the face in the upper half.
    let wide = (sh as i32 * w / h).min(sw as i32);
    let high = wide * h / w;
    let mut data = BitmapData { width: 0, height: 0, stride: 0, format: 0, scan0: std::ptr::null_mut(), reserved: 0 };
    let part = [(sw as i32 - wide) / 2, 0, wide, high];
    // SAFETY: src is live and `part` lies in it; `data` is filled in when this succeeds.
    if unsafe { GdipBitmapLockBits(src.0, &part, LOCK_READ, PIXEL_FORMAT_RGB, &mut data) } != 0 { return None }
    // SAFETY: until it's unlocked, `high` rows of `stride` bytes are readable from `scan0`: a positive stride, as Windows made the buffer.
    let rgba = (data.stride >= wide * 3 && !data.scan0.is_null()).then(|| fit(unsafe { std::slice::from_raw_parts(data.scan0, (data.stride * high) as usize) }, data.stride as usize, (wide, high), (w, h)));
    // SAFETY: what was locked above, once.
    unsafe { GdipBitmapUnlockBits(src.0, &mut data) };
    rgba
}

/// BGR rows of `stride` bytes as RGBA in another size, each pixel between its four nearest as GDI+ has it, in a tenth of its time.
fn fit(bgr: &[u8], stride: usize, (sw, sh): (i32, i32), (w, h): (i32, i32)) -> Vec<u8> {
    let near = |i: i32, from: i32, to: i32| { let at = i as i64 * from as i64 * 256 / to as i64; let a = (at >> 8) as usize; (a, (a + 1).min(from as usize - 1), (at & 255) as u32) };
    let across: Vec<_> = (0..w).map(|x| { let (l, r, f) = near(x, sw, w); (l * 3, r * 3, f) }).collect();
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        let (top, low, fy) = near(y, sh, h);
        let (top, low) = (&bgr[top * stride..][..sw as usize * 3], &bgr[low * stride..][..sw as usize * 3]);
        out.extend(across.iter().flat_map(|&(l, r, fx)| {
            let (a, b, c, d): (&[u8; 3], &[u8; 3], &[u8; 3], &[u8; 3]) = (top[l..l + 3].try_into().unwrap(), top[r..r + 3].try_into().unwrap(), low[l..l + 3].try_into().unwrap(), low[r..r + 3].try_into().unwrap());
            let mix = |n: usize| (((a[n] as u32 * (256 - fx) + b[n] as u32 * fx) * (256 - fy) + (c[n] as u32 * (256 - fx) + d[n] as u32 * fx) * fy + 0x8000) >> 16) as u8;
            [mix(2), mix(1), mix(0), 255]
        }));
    }
    out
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

// ---------------------------------------------------------------------------------------------
// Drawing
// ---------------------------------------------------------------------------------------------

/// Barlow Regular, Medium and SemiBold, for the window too: `include_bytes!` in two places puts a font in the exe twice.
pub static BARLOW: [&[u8]; 3] = [include_bytes!("../../assets/Barlow-Regular.ttf"), include_bytes!("../../assets/Barlow-Medium.ttf"), include_bytes!("../../assets/Barlow-SemiBold.ttf")];

/// GDI+ with these fonts loaded, and Barlow. They stay for as long as Locket runs: taking a font away makes the same font
/// loaded again write nothing, so text would vanish once League's own fonts arrive.
fn faces(files: Fonts) -> Option<*mut c_void> {
    static LOADED: std::sync::Mutex<Vec<(&'static Fonts, usize)>> = std::sync::Mutex::new(vec![]);
    gdiplus()?;
    let mut loaded = LOADED.lock().unwrap_or_else(|p| p.into_inner());
    if let Some((_, faces)) = loaded.iter().find(|l| *l.0 == files) { return Some(*faces as *mut c_void) }
    let mut faces = std::ptr::null_mut();
    // SAFETY: a valid out-pointer. The bytes of the fonts are never freed.
    unsafe {
        if GdipNewPrivateFontCollection(&mut faces) != 0 || faces.is_null() { return None }
        let files: &'static Fonts = Box::leak(Box::new(files));
        for f in files.iter().flatten().map(|f| &f[..]).chain(BARLOW[1..].iter().copied()) { GdipPrivateAddMemoryFont(faces, f.as_ptr().cast(), f.len() as i32); }
        loaded.push((files, faces as usize));
    }
    Some(faces)
}

impl Painter {
    pub fn new(files: Fonts) -> Option<Painter> {
        let faces = faces(files)?;
        let family = |name: &str, from: *mut c_void| -> Option<Family> {
            let w = wide(name);
            let mut raw: *mut c_void = std::ptr::null_mut();
            // SAFETY: name is NUL-terminated; the collection is live, or null for installed fonts; freed by GpFontFamily.
            let st = unsafe { GdipCreateFontFamilyFromName(w.as_ptr(), from, &mut raw) };
            if st != 0 || raw.is_null() { return None }
            let family = GpFontFamily(raw);
            let (mut up, mut em) = (0u16, 0u16);
            // SAFETY: a live family and valid out-pointers.
            unsafe { GdipGetCellAscent(family.0, 0, &mut up); GdipGetEmHeight(family.0, 0, &mut em); }
            Some(Family { family, up: up as f32 / em.max(1) as f32 })
        };
        let of = |name: &str, own: &str| family(name, faces).or_else(|| family(own, faces)).or_else(|| family("Segoe UI", std::ptr::null_mut()));
        let families = [of("Beaufort for LOL", "Barlow SemiBold")?, of("Spiegel SemiBold", "Barlow SemiBold")?, of("Spiegel Regular", "Barlow Medium")?];
        let (mut generic, mut format): (*mut c_void, *mut c_void) = (std::ptr::null_mut(), std::ptr::null_mut());
        // SAFETY: GDI+ keeps its shared format; the clone is ours and deleted by GpStringFormat. NoWrap, NoClip, and spaces at the end count.
        unsafe {
            if GdipStringFormatGetGenericTypographic(&mut generic) != 0 || GdipCloneStringFormat(generic, &mut format) != 0 || format.is_null() { return None }
            GdipSetStringFormatFlags(format, 0x1000 | 0x4000 | 0x800);
        }
        Some(Painter { fonts: HashMap::new(), pics: HashMap::new(), format: GpStringFormat(format), families })
    }

    fn font(&mut self, face: Face, px: f32) -> Option<*mut c_void> {
        let key = ((px * 100.0).round() as i32, face);
        if !self.fonts.contains_key(&key) {
            let family = &self.families[face as usize];
            let mut raw: *mut c_void = std::ptr::null_mut();
            // SAFETY: family is live, the size positive, unit Pixel; owned and freed by GpFont.
            if px <= 0.0 || unsafe { GdipCreateFont(family.family.0, px, 0, UNIT_PIXEL, &mut raw) } != 0 || raw.is_null() { return None }
            self.fonts.insert(key, GpFont(raw));
        }
        self.fonts.get(&key).map(|f| f.0)
    }

    fn pic(&mut self, pic: Pic, z: i32, bytes: &dyn Fn(Pic) -> Option<Vec<u8>>) -> Option<*mut c_void> {
        if z <= 0 { return None }
        if !self.pics.contains_key(&(pic, z)) {
            // One that's missing may still be on its way, so only good ones are remembered.
            let src = decode(&bytes(pic)?)?;
            self.pics.insert((pic, z), small(src.0, z)?);
        }
        self.pics.get(&(pic, z)).map(|i| i.image.0)
    }

    pub fn draw(&mut self, piece: &Piece, bytes: &dyn Fn(Pic) -> Option<Vec<u8>>) -> Image {
        let (width, height) = (piece.w.max(1), piece.h.max(1));
        let mut pixels = vec![0u32; (width as usize) * (height as usize)];
        // A resized game changes every size; drop old copies rather than grow forever.
        if self.pics.len() > 40 { self.pics.clear() }
        if self.fonts.len() > 60 { self.fonts.clear() }
        let (mut raw, mut gfx): (*mut c_void, *mut c_void) = (std::ptr::null_mut(), std::ptr::null_mut());
        // SAFETY: pixels holds width*height premultiplied BGRA words for as long as the bitmap lives; both objects are
        // freed by their wrappers before `pixels` is given away, and all drawing is waited for.
        unsafe {
            if GdipCreateBitmapFromScan0(width, height, width * 4, PIXEL_FORMAT_PARGB, pixels.as_mut_ptr(), &mut raw) == 0 && !raw.is_null() {
                let bitmap = GpImage(raw);
                if GdipGetImageGraphicsContext(bitmap.0, &mut gfx) == 0 && !gfx.is_null() {
                    let gfx = GpGraphics(gfx);
                    GdipSetSmoothingMode(gfx.0, SMOOTHING_ANTIALIAS);
                    GdipSetPixelOffsetMode(gfx.0, PIXEL_OFFSET_HIGH_QUALITY);
                    GdipSetTextRenderingHint(gfx.0, TEXT_RENDER_ANTIALIAS);
                    GdipSetCompositingMode(gfx.0, COMPOSITING_SOURCE_OVER);
                    GdipSetCompositingQuality(gfx.0, COMPOSITING_QUALITY_HIGH);
                    GdipGraphicsClear(gfx.0, 0);
                    for op in &piece.ops { self.op(gfx.0, op, bytes) }
                    GdipFlush(gfx.0, FLUSH_SYNC);
                }
            }
        }
        Image { width, height, pixels }
    }

    fn op(&mut self, g: *mut c_void, op: &Op, bytes: &dyn Fn(Pic) -> Option<Vec<u8>>) {
        let px = |v: f32| v.round() as i32;
        match op {
            Op::Line { at, wide, color } => {
                // GDI+ draws no line from a point to itself, not even its round ends.
                if at.iter().all(|p| *p == at[0]) { return dot(g, *color, at[0], wide / 2.0) }
                let points: Vec<PointF> = at.iter().map(|p| PointF { x: p.0, y: p.1 }).collect();
                // SAFETY: live graphics and pen; the points outlive the call.
                if let Some(p) = pen(*color, *wide) { unsafe { GdipDrawLines(g, p.0, points.as_ptr(), points.len() as i32); } }
            }
            Op::Curve { light, at: [x, y, w, h], line, colors } => {
                if *w < 1 || *h < 1 { return }
                let rgb = colors.map(|c| [(c >> 16) as u8, (c >> 8) as u8, c as u8]);
                lay(g, &looks::light(light, *w as u32, *h as u32, *line, true, rgb), *x, *y, 1.0);
            }
            Op::Dot { x, y, r, color } => dot(g, *color, (*x, *y), *r),
            Op::Card { x, y, w, h, lit } => {
                let [x, y, w, h] = [*x, *y, *w, *h].map(f32::round);
                for i in 1..5 { let i = i as f32; fill(g, 0x10000000, [x - i, y + 2.0 - i, w + 2.0 * i, h + 2.0 * i]) }
                card(g, [x, y, w, h], *lit);
            }
            Op::Bar { x, to, y, h, colors: [a, b], edge } => {
                let (l, r, high) = (x.min(*to).round(), x.max(*to).round(), h.round().max(1.0));
                let top = (y - high / 2.0).round();
                if *edge { fill(g, 0xCC02080A, [l - 1.0, top - 1.0, r - l + 2.0, high + 2.0]) }
                let wide = (r - l) as i32;
                for i in 0..wide { let t = (i as f32 + 0.5) / wide as f32; fill(g, blend(*a, *b, if to > x { t } else { 1.0 - t }), [l + i as f32, top, 1.0, high]) }
            }
            Op::Gem { x, y, r } => { gem(g, 0xFF040A0C, (*x, *y), r + 1.2); gem(g, 0xFF8C6F39, (*x, *y), *r) }
            Op::Shade { x, y, w, h } => {
                let (top, rows) = (px(*y), px(*h));
                for i in 0..rows {
                    let t = (i as f32 + 0.5) / rows as f32;
                    let a = 216.0 * if t < 0.58 { t / 0.58 } else { (1.0 - t) / 0.42 };
                    fill(g, (a.round() as u32) << 24 | 0x02060A, [x.round(), (top + i) as f32, w.round(), 1.0]);
                }
            }
            Op::Grab { x, y, w, h } => fill(g, 0x01000000, [*x, *y, *w, *h]),
            Op::Row { bits, x, y, w, size, side, face, under } => {
                let mut size = *size;
                let mut wide = bits.iter().map(|b| self.bit(g, *face, b, size)).sum::<f32>();
                if wide > *w {
                    size *= w / wide;
                    wide = bits.iter().map(|b| self.bit(g, *face, b, size)).sum();
                }
                let from = match side { Side::Left => *x, Side::Centre => x - wide / 2.0, Side::Right => x - wide };
                if let Some(Under { left, right, y, h, lit }) = under { let l = (from - left).round(); card(g, [l, y.round(), (from + wide + right).round() - l, h.round()], *lit) }
                let mut at = from;
                for b in bits {
                    // Icons stand around the middle of the letters.
                    let (high, middle) = (icon(b) * size, y - 0.35 * size);
                    let square = [px(at), px(middle - high / 2.0), px(high), px(high)];
                    match b {
                        Bit::Say(say, color) => self.say(g, *face, say, at, *y, size, *color),
                        Bit::Number(say, color) => self.say(g, Face::League, say, at, *y, size, *color),
                        Bit::Rule => fill(g, 0x775B4A28, [(at + self.bit(g, *face, b, size) / 2.0).round(), (middle - 0.8 * size).round(), 1.0, (1.6 * size).round()]),
                        // Without its picture there's nothing to show: a grey box would only be in the way.
                        Bit::Icon(name) => if let Some(p) = self.pic(Pic::Own(name), square[2], bytes) { paste(g, p, square) },
                        Bit::Item(id) => if let Some(p) = self.pic(Pic::Item(*id), square[2], bytes) { paste(g, p, square); frame(g, 0xFF5B4A28, square.map(|n| n as f32)) },
                        Bit::Key { champion, key } => {
                            let here = self.pic(Pic::Ability(*champion, *key), square[2], bytes);
                            if let Some(p) = here { paste(g, p, square); frame(g, 0xFF6B5A33, square.map(|n| n as f32)) }
                            // The key at its lower left corner, as on League's own bar. Without the picture it stands alone, as large as the words.
                            let (key, z) = (key.to_string(), if here.is_some() { size * 0.66 } else { size * 0.9 });
                            let w = (self.wide(g, Face::League, z, &key) + z * 0.55).round();
                            let (h, foot) = ((z * 1.2).round(), if here.is_some() { (square[1] + square[3]) as f32 } else { (y + size * 0.2).round() });
                            let tag = [square[0] as f32, foot - h, w, h];
                            fill(g, 0xFF081214, tag);
                            frame(g, 0xFF6B5A33, tag);
                            let left = tag[0] + (w - self.wide(g, Face::League, z, &key)) / 2.0;
                            let top = foot - h / 2.0 + 0.33 * z - self.families[0].up * z;
                            self.write(g, Face::League, z, &key, left, top, 0xFFF0E6D2);
                        }
                    }
                    at += self.bit(g, *face, b, size);
                }
            }
        }
    }

    /// How much room one part of a row takes.
    fn bit(&mut self, g: *mut c_void, face: Face, b: &Bit, size: f32) -> f32 {
        match b { Bit::Say(say, _) => self.wide(g, face, size, say), Bit::Number(say, _) => self.wide(g, Face::League, size, say), Bit::Rule => 1.6 * size, Bit::Key { .. } => (icon(b) + 0.12) * size, _ => (icon(b) + 0.35) * size }
    }

    /// Words with League's own small shadow, and a soft edge outside it.
    #[allow(clippy::too_many_arguments)]
    fn say(&mut self, g: *mut c_void, face: Face, say: &str, left: f32, y: f32, size: f32, color: u32) {
        let top = y - self.families[face as usize].up * size;
        for i in 0..8 { let a = i as f32 * std::f32::consts::TAU / 8.0; self.write(g, face, size, say, left + 1.4 * a.cos(), top + 1.4 * a.sin(), 0x48000000) }
        self.write(g, face, size, say, left + 1.0, top + 1.0, 0xFF000000);
        self.write(g, face, size, say, left, top, color);
    }

    fn wide(&mut self, g: *mut c_void, face: Face, size: f32, say: &str) -> f32 {
        let Some(font) = self.font(face, size) else { return 0.0 };
        let w: Vec<u16> = say.encode_utf16().collect();
        let layout = RectF { x: 0.0, y: 0.0, width: 100000.0, height: 100000.0 };
        let mut bounds = RectF { x: 0.0, y: 0.0, width: 0.0, height: 0.0 };
        // SAFETY: live graphics, font and format; w and layout outlive the call; bounds is a valid out-pointer.
        unsafe { GdipMeasureString(g, w.as_ptr(), w.len() as i32, font, &layout, self.format.0, &mut bounds, std::ptr::null_mut(), std::ptr::null_mut()); }
        bounds.width
    }

    #[allow(clippy::too_many_arguments)]
    fn write(&mut self, g: *mut c_void, face: Face, size: f32, say: &str, x: f32, y: f32, color: u32) {
        let w: Vec<u16> = say.encode_utf16().collect();
        let layout = RectF { x, y, width: 100000.0, height: 100000.0 };
        let (Some(font), Some(b)) = (self.font(face, size), brush(color)) else { return };
        // SAFETY: live graphics, font, format and brush; w and layout outlive the call.
        unsafe { GdipDrawString(g, w.as_ptr(), w.len() as i32, font, &layout, self.format.0, b.0); }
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
        unsafe { GdipSaveImageToFile(bitmap.0, filename.as_ptr(), &PNG_ENCODER, std::ptr::null_mut()) == 0 }
    }
}

fn brush(color: u32) -> Option<GpBrush> {
    let mut raw: *mut c_void = std::ptr::null_mut();
    // SAFETY: a new brush or a failure; freed by GpBrush.
    let st = unsafe { GdipCreateSolidFill(color, &mut raw) };
    (st == 0 && !raw.is_null()).then_some(GpBrush(raw))
}

fn pen(color: u32, wide: f32) -> Option<GpPen> {
    let mut raw: *mut c_void = std::ptr::null_mut();
    // SAFETY: a new pen or a failure; freed by GpPen. Round ends and corners.
    unsafe {
        if GdipCreatePen1(color, wide, UNIT_PIXEL, &mut raw) != 0 || raw.is_null() { return None }
        let pen = GpPen(raw);
        GdipSetPenLineCap197819(pen.0, 2, 2, 0);
        GdipSetPenLineJoin(pen.0, 2);
        Some(pen)
    }
}

fn dot(g: *mut c_void, color: u32, (x, y): (f32, f32), r: f32) {
    // SAFETY: live graphics and brush.
    if let Some(b) = brush(color) { unsafe { GdipFillEllipse(g, b.0, x - r, y - r, 2.0 * r, 2.0 * r); } }
}

/// How high an icon in a row is, for a size of 1.
fn icon(b: &Bit) -> f32 { match b { Bit::Say(..) | Bit::Number(..) | Bit::Rule => 0.0, Bit::Key { .. } => 1.65, Bit::Item(_) => 1.27, Bit::Icon(_) => 1.2 } }

/// Between two colours, `t` from 0 to 1.
fn blend(a: u32, b: u32, t: f32) -> u32 { (0..4).fold(0, |all, n| { let of = |c: u32| (c >> (8 * n) & 255) as f32; all | ((of(a) + (of(b) - of(a)) * t).round() as u32) << (8 * n) }) }

/// A line of one pixel along the inside of a rectangle's edge.
fn frame(g: *mut c_void, color: u32, [x, y, w, h]: [f32; 4]) {
    for side in [[x, y, w, 1.0], [x, y + h - 1.0, w, 1.0], [x, y + 1.0, 1.0, h - 2.0], [x + w - 1.0, y + 1.0, 1.0, h - 2.0]] { fill(g, color, side) }
}

/// League's plate on whole pixels: dark teal, a brass edge with its corners cut, and a dark line around it.
fn card(g: *mut c_void, [x, y, w, h]: [f32; 4], lit: bool) {
    for side in [[x + 1.0, y - 1.0, w - 2.0, 1.0], [x + 1.0, y + h, w - 2.0, 1.0], [x - 1.0, y + 1.0, 1.0, h - 2.0], [x + w, y + 1.0, 1.0, h - 2.0]] { fill(g, 0xE001080A, side) }
    for i in 1..h as i32 - 1 { fill(g, blend(0xEC0B1B1E, 0xF4061114, i as f32 / h), [x + 1.0, y + i as f32, w - 2.0, 1.0]) }
    if lit { for i in 1..6 { let i = i as f32; frame(g, ((0x30 as f32 * (1.0 - i / 6.0)) as u32) << 24 | 0xC8AA6E, [x + i, y + i, w - 2.0 * i, h - 2.0 * i]) } }
    let edge = if lit { 0xFFC8AA6E } else { 0xFF5B4A28 };
    for side in [[x + 1.0, y, w - 2.0, 1.0], [x + 1.0, y + h - 1.0, w - 2.0, 1.0], [x, y + 1.0, 1.0, h - 2.0], [x + w - 1.0, y + 1.0, 1.0, h - 2.0]] { fill(g, edge, side) }
    fill(g, 0x22C8AA6E, [x + 1.0, y + 1.0, w - 2.0, 1.0]);
}

/// A square standing on its corner.
fn gem(g: *mut c_void, color: u32, (x, y): (f32, f32), r: f32) {
    let at = [(0.0, -r), (r, 0.0), (0.0, r), (-r, 0.0)].map(|(dx, dy)| PointF { x: x + dx, y: y + dy });
    // SAFETY: live graphics and brush; the four points outlive the call.
    if let Some(b) = brush(color) { unsafe { GdipFillPolygon(g, b.0, at.as_ptr(), 4, 0); } }
}

fn fill(g: *mut c_void, color: u32, [x, y, w, h]: [f32; 4]) {
    // SAFETY: live graphics and brush; GDI+ clips to the target bitmap.
    if let Some(b) = brush(color) { unsafe { GdipFillRectangle(g, b.0, x, y, w, h); } }
}

/// One of the window's pictures at its own size, `seen` as much as it says.
fn lay(g: *mut c_void, p: &looks::Picture, x: i32, y: i32, seen: f32) {
    let (w, h) = (p.w as i32, p.h as i32);
    let mut pixels: Vec<u32> = p.rgba.chunks_exact(4).map(|c| {
        let a = c[3] as f32 * seen;
        let of = |v: u8| (v as f32 * a / 255.0) as u32;
        (a as u32) << 24 | of(c[0]) << 16 | of(c[1]) << 8 | of(c[2])
    }).collect();
    let mut raw: *mut c_void = std::ptr::null_mut();
    // SAFETY: `pixels` holds w*h premultiplied words and outlives the bitmap, which its wrapper frees; the drawing is waited for.
    unsafe {
        if GdipCreateBitmapFromScan0(w, h, w * 4, PIXEL_FORMAT_PARGB, pixels.as_mut_ptr(), &mut raw) != 0 || raw.is_null() { return }
        let image = GpImage(raw);
        paste(g, image.0, [x, y, w, h]);
        GdipFlush(g, FLUSH_SYNC);
    }
}

/// A picture at its own size.
fn paste(g: *mut c_void, pic: *mut c_void, [x, y, w, h]: [i32; 4]) {
    // SAFETY: live graphics and picture; without attributes, callback or data.
    unsafe { GdipDrawImageRectRectI(g, pic, x, y, w, h, 0, 0, w, h, UNIT_PIXEL, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()); }
}

// ---------------------------------------------------------------------------------------------
// League's window, the Tab key and our own windows
// ---------------------------------------------------------------------------------------------

// SAFETY: both names are NUL-terminated or null, and outlive the call.
fn stand_in() -> isize { unsafe { FindWindowW(wide("RiotWindowClass").as_ptr(), std::ptr::null()) } }

/// League's game window is open, in front or not.
pub fn running() -> bool { stand_in() != 0 }

/// League's game window, only while it is in front and not minimised: left, top, right and bottom of
/// its client area on screen, in physical pixels.
pub fn game() -> Option<(i32, i32, i32, i32)> {
    // Physical pixels on this thread: the exe has no DPI manifest, so Windows would otherwise
    // hand back scaled coordinates that do not match where UpdateLayeredWindow puts the panel.
    // SAFETY: sets a documented per-thread DPI awareness context; has no other effect.
    unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); }
    // SAFETY: all calls take simple value/out-pointers that outlive each call.
    unsafe {
        // A hidden desktop has no window in front, so a test goes by the class alone.
        let hwnd = if crate::win::test() { stand_in() } else { GetForegroundWindow() };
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
        Some((pt.x, pt.y, pt.x + w, pt.y + h))
    }
}

/// True while the scoreboard's key is held, usually Tab. Reads the key's state only; no hook, and League still sees the key.
pub fn held(any: &[Vec<i32>]) -> bool {
    // Nor does it have a keyboard: there the stand-in's title says it.
    if crate::win::test() { let mut b = [0u16; 4]; return unsafe { GetWindowTextW(stand_in(), b.as_mut_ptr(), 4) } == 3 && b[..3] == [84, 97, 98] }
    // SAFETY: GetAsyncKeyState just reads global key state and cannot fail the process.
    any.iter().any(|all| !all.is_empty() && all.iter().all(|&k| ((unsafe { GetAsyncKeyState(k) } as u16) & 0x8000) != 0))
}

#[derive(Default)]
struct Drag {
    hwnd: isize,
    active: bool,
    grab: (i32, i32),
    bounds: (i32, i32, i32, i32),
    moved: Option<(i32, i32)>,
    reset: bool,
}

static DRAG: std::sync::Mutex<Drag> = std::sync::Mutex::new(Drag { hwnd: 0, active: false, grab: (0, 0), bounds: (0, 0, 0, 0), moved: None, reset: false });

unsafe extern "system" fn panel_proc(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> isize {
    match msg {
        // WM_MOUSEACTIVATE => MA_NOACTIVATE: dragging never steals focus from League.
        0x0021 => 3,
        // Double-click or right-click while Tab is held puts a mark back in its usual place.
        0x0203 | 0x0204 => {
            if let Ok(mut d) = DRAG.lock() { (d.hwnd, d.active, d.moved, d.reset) = (hwnd, false, None, true); }
            unsafe { ReleaseCapture(); }
            0
        }
        // WM_LBUTTONDOWN: start dragging.
        0x0201 => {
            let (mut pt, mut rc) = (Point { x: 0, y: 0 }, Rect { left: 0, top: 0, right: 0, bottom: 0 });
            if unsafe { GetCursorPos(&mut pt) != 0 && GetWindowRect(hwnd, &mut rc) != 0 }
                && let Ok(mut d) = DRAG.lock()
            {
                (d.hwnd, d.active, d.moved, d.reset) = (hwnd, true, None, false);
                d.grab = (pt.x - rc.left, pt.y - rc.top);
                drop(d);
                unsafe { SetCapture(hwnd); }
            }
            0
        }
        // WM_MOUSEMOVE: move smoothly within League's client bounds.
        0x0200 => {
            let mut next = None;
            if let Ok(mut d) = DRAG.lock() && d.active && d.hwnd == hwnd {
                let (mut pt, mut rc) = (Point { x: 0, y: 0 }, Rect { left: 0, top: 0, right: 0, bottom: 0 });
                if unsafe { GetCursorPos(&mut pt) != 0 && GetWindowRect(hwnd, &mut rc) != 0 } {
                    let (w, h) = (rc.right - rc.left, rc.bottom - rc.top);
                    let nx = (pt.x - d.grab.0).clamp(d.bounds.0, (d.bounds.2 - w).max(d.bounds.0));
                    let ny = (pt.y - d.grab.1).clamp(d.bounds.1, (d.bounds.3 - h).max(d.bounds.1));
                    // A click that goes nowhere moves nothing.
                    if (nx, ny) != (rc.left, rc.top) { d.moved = Some((nx, ny)); next = d.moved }
                }
            }
            if let Some((nx, ny)) = next {
                unsafe { SetWindowPos(hwnd, 0, nx, ny, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); }
            }
            0
        }
        // WM_LBUTTONUP / WM_CAPTURECHANGED: finish drag.
        0x0202 => {
            if let Ok(mut d) = DRAG.lock() && d.hwnd == hwnd { d.active = false; }
            unsafe { ReleaseCapture(); }
            0
        }
        0x0215 => {
            if let Ok(mut d) = DRAG.lock() && d.hwnd == hwnd { d.active = false; }
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

impl Panel {
    pub fn new() -> Option<Panel> {
        // Physical pixels on this thread, for the same reason as in `game()`.
        // SAFETY: sets a documented per-thread DPI awareness context; has no other effect.
        unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); }
        // SAFETY: GetModuleHandleW(null) just returns this exe's module handle.
        let instance = unsafe { GetModuleHandleW(std::ptr::null()) };
        let class = wide("locket-panel");
        let title = wide("Locket");
        let wc = WndClassEx {
            cb_size: size_of::<WndClassEx>() as u32,
            style: CS_DBLCLKS,
            wnd_proc: Some(panel_proc),
            cls_extra: 0,
            wnd_extra: 0,
            instance,
            icon: 0,
            cursor: unsafe { LoadCursorW(0, IDC_SIZEALL) },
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

    /// Toggle click-through off while `unlocked` (Tab held) so the player can drag this panel like Blitz. Only one is dragged at a time.
    pub fn set_movable(&mut self, unlocked: bool, bounds: Option<(i32, i32, i32, i32)>) {
        let mut release = false;
        if let Ok(mut d) = DRAG.lock() {
            if let Some(b) = bounds { d.bounds = b; }
            if !unlocked && d.active && d.hwnd == self.hwnd { d.active = false; release = true; }
        }
        if release { unsafe { ReleaseCapture(); } }
        // SAFETY: self.hwnd is a live window; only toggles WS_EX_TRANSPARENT when needed.
        unsafe {
            let ex = GetWindowLongW(self.hwnd, GWL_EXSTYLE) as u32;
            let want = if unlocked { ex & !WS_EX_TRANSPARENT } else { ex | WS_EX_TRANSPARENT };
            if want != ex { SetWindowLongW(self.hwnd, GWL_EXSTYLE, want as i32); }
        }
    }

    pub fn dragging(&self) -> bool {
        DRAG.lock().is_ok_and(|d| d.hwnd == self.hwnd && d.active)
    }

    pub fn take_drag(&self) -> (Option<(i32, i32)>, bool) {
        DRAG.lock().ok().filter(|d| d.hwnd == self.hwnd && !d.active)
            .map(|mut d| (d.moved.take(), std::mem::take(&mut d.reset)))
            .unwrap_or((None, false))
    }

    /// Handle waiting messages for all of this thread's windows; never blocks.
    pub fn pump() {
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
    use crate::hud::{self, tests::{full, late, ten}};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    /// The window test and the handle-count test must not overlap: a window is a USER object.
    static WINDOW_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn all(w: i32, h: i32, size: f32) -> [(&'static str, Vec<Piece>); 3] {
        let ((teams, plan, lane), at) = (ten(), (w as f32, h as f32));
        [("playing", hud::playing(at, size, &full())), ("late", hud::playing(at, size, &late())), ("loading", hud::loading(at, &teams, &plan, &lane))]
    }

    /// What this PC already has of Riot's pictures; a test never fetches any.
    fn here(pic: Pic) -> Option<Vec<u8>> {
        let version = || Some(std::fs::read_to_string(crate::statics::dir().join("patch.txt")).ok()?.trim().to_string());
        match pic {
            Pic::Own(rank) => crate::riot::icon(rank).map(<[u8]>::to_vec),
            Pic::Ability(c, key) => crate::statics::saved_icon(&crate::cards::icon(&version()?, c, key)?),
            Pic::Item(id) => crate::statics::saved_icon(&format!("cdn/{}/img/item/{id}.png", version()?)),
        }
    }
    fn painter() -> Painter { Painter::new(crate::statics::FONTS.map(crate::statics::saved_font)).expect("GDI+ did not start") }

    #[test]
    fn pieces_are_drawn_the_same_every_time_and_premultiplied() {
        // With what this PC has, before any picture or font has arrived, and with a broken font.
        let bad = [Some(vec![1, 2, 3]), None, None];
        for (bytes, mut p) in [(&here as &dyn Fn(Pic) -> Option<Vec<u8>>, painter()), (&|_| None, Painter::new(Fonts::default()).unwrap()), (&here, Painter::new(bad).unwrap())] {
            for piece in all(1920, 1080, 1.0).iter().flat_map(|a| &a.1) {
                let a = p.draw(piece, bytes);
                assert_eq!((a.width, a.height, a.pixels.len()), (piece.w, piece.h, (piece.w * piece.h) as usize));
                assert_eq!(a.pixels, p.draw(piece, bytes).pixels);
                assert!(a.pixels.iter().any(|&p| p >> 24 > 90), "piece {} is empty", piece.key);
                assert!(a.pixels.iter().all(|&p| { let alpha = p >> 24; (p & 255) <= alpha && (p >> 8 & 255) <= alpha && (p >> 16 & 255) <= alpha }), "piece {} isn't premultiplied", piece.key);
            }
        }
    }

    #[test]
    fn nothing_is_cut_off_at_the_edge_of_its_window() {
        // At the smallest words and the largest: what touches the edge would be cut. The shade on a card is meant to.
        for (w, h, size) in [(1920, 1080, 1.0), (1920, 1080, 0.65), (1280, 720, 0.5), (2560, 1440, 1.0)] {
            let mut p = painter();
            for q in &all(w, h, size)[0].1 {
                let i = p.draw(q, &here);
                let edge = |x: i32, y: i32| i.pixels[(y * q.w + x) as usize] >> 24 > 60;
                let cut = [(0..q.w).any(|x| edge(x, 0)), (0..q.w).any(|x| edge(x, q.h - 1)), (0..q.h).any(|y| edge(0, y)), (0..q.h).any(|y| edge(q.w - 1, y))];
                assert_eq!(cut, [false; 4], "top, bottom, left, right of piece {} at {w}x{h}, {size}: {}x{}", q.key, q.w, q.h);
            }
        }
    }

    #[test]
    fn words_while_playing_have_the_room_they_need() {
        // A row that's too narrow makes its words smaller, under what can be read. With all the room there is they look the same.
        for (w, h, size) in [(1920, 1080, 1.0), (1366, 768, 1.0), (1280, 720, 1.0), (1280, 720, 0.5)] {
            let mut p = painter();
            for q in &all(w, h, size)[0].1 {
                let mut free = q.clone();
                for o in &mut free.ops { if let Op::Row { w, .. } = o { *w = 9999.0 } }
                assert!(p.draw(q, &here) == p.draw(&free, &here), "piece {} at {w}x{h}, {size}", q.key);
            }
        }
    }

    #[test]
    fn a_new_painter_still_writes_once_the_old_one_is_gone() {
        let seen = |p: &mut Painter| all(1920, 1080, 1.0).iter().flat_map(|a| &a.1).filter(|x| x.key == 20 || x.key < 10).all(|x| p.draw(x, &here).pixels.iter().any(|&p| p >> 24 > 90));
        let mut brush = painter();
        for n in 0..25 {
            assert!(seen(&mut brush), "before swap {n}");
            brush = painter();
            assert!(seen(&mut brush), "after swap {n}");
        }
    }

    #[test]
    fn missing_and_damaged_pictures_leave_no_box() {
        let piece = Piece { key: 0, x: 0, y: 0, w: 60, h: 60, ops: vec![Op::Row { bits: vec![Bit::Icon("rank-gold")], x: 5.0, y: 40.0, w: 50.0, size: 30.0, side: Side::Left, face: Face::League, under: None }] };
        for bytes in [None, Some(vec![]), Some(vec![0x89, 0x50, 0x4E, 0x47, 0, 0, 0, 1, 2])] {
            assert!(painter().draw(&piece, &|_| bytes.clone()).pixels.iter().all(|p| *p == 0));
        }
    }

    #[test]
    fn long_words_get_smaller_and_never_leave_their_card() {
        let mut p = painter();
        for face in [Face::League, Face::Label, Face::Small] {
            let say = "Only plays Aurelion Sol and says so at length to everyone who asks".to_string();
            let i = p.draw(&Piece { key: 0, x: 0, y: 0, w: 260, h: 40, ops: vec![Op::Row { bits: vec![Bit::Say(say, 0xFFFFFFFF)], x: 130.0, y: 26.0, w: 240.0, size: 20.0, side: Side::Centre, face, under: None }] }, &here);
            assert!((0..40).all(|y| [0, 5, 254, 259].iter().all(|x| i.pixels[y * 260 + x] >> 24 == 0)));
        }
    }

    #[test]
    fn three_hundred_draws_do_not_leak_gdi_objects() {
        let _guard = WINDOW_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let mut p = painter();
        let pieces: Vec<Piece> = all(960, 540, 1.0).into_iter().flat_map(|a| a.1).collect();
        for q in &pieces { p.draw(q, &here); } // fill caches first
        // SAFETY: GetCurrentProcess returns a pseudo handle; GetGuiResources only reads its counts.
        let count = || unsafe { GetGuiResources(GetCurrentProcess(), GR_GDIOBJECTS) };
        let before = count();
        for _ in 0..20 { for q in &pieces { p.draw(q, &here); } }
        // GDI handles are the ones drawing could leak: by the hundred, not the odd one from another test.
        assert!(count() < before + 20, "{before} GDI objects before, {} after", count());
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
        Panel::pump();
        // SAFETY: read-only queries.
        assert_eq!(unsafe { (GetForegroundWindow(), IsWindowVisible(panel.hwnd)) }, (before, 1), "shown without taking focus");
        panel.set_movable(true, Some((0, 0, 1920, 1080)));
        assert_eq!(unsafe { GetWindowLongW(panel.hwnd, GWL_EXSTYLE) } as u32 & WS_EX_TRANSPARENT, 0, "unlocked for dragging");
        panel.set_movable(false, None);
        assert_ne!(unsafe { GetWindowLongW(panel.hwnd, GWL_EXSTYLE) } as u32 & WS_EX_TRANSPARENT, 0, "click-through restored");
        assert_eq!(unsafe { GetForegroundWindow() }, before, "toggling drag never steals focus");
        panel.hide();
        // SAFETY: a read-only query.
        assert_eq!(unsafe { IsWindowVisible(panel.hwnd) }, 0);
        drop(panel);
    }


    #[test]
    fn no_game_is_found_without_one() {
        // x.cmd keeps tests out of a running game, so League is not the foreground window here.
        assert!(game().is_none());
    }

    /// All marks at their places, on a plain ground, to be laid over a picture of the game.
    #[test]
    fn pictures() {
        let dir = Path::new("target/x/panel");
        std::fs::create_dir_all(dir).unwrap();
        let mut p = painter();
        let mut timing = String::new();
        for (w, h) in [(1920, 1080), (1366, 768)] {
            for (name, pieces) in all(w, h, hud::size(0.0)) {
                let mut whole = Image { width: w, height: h, pixels: vec![0; (w * h) as usize] };
                let start = std::time::Instant::now();
                for q in &pieces {
                    let i = p.draw(q, &here);
                    for y in 0..q.h { for x in 0..q.w { whole.pixels[((q.y + y) * w + q.x + x) as usize] = i.pixels[(y * q.w + x) as usize] } }
                }
                timing += &format!("{name} {w}x{h}: {:.1} ms for {} pieces\n", start.elapsed().as_secs_f64() * 1000.0, pieces.len());
                assert!(p.save_png(&whole, &dir.join(format!("{name}-{w}.png"))));
            }
        }
        let _ = std::fs::write(dir.join("time.txt"), timing);
    }
}
