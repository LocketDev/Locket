//! The installer's one window, drawn as design/installer.html has it: the app's colours, its font and a champion.
//! With GDI+, which every Windows has, because Rune would make this small program as big as Locket.
//! Its three buttons are Windows' own, only drawn by us: that gives them Tab, Space and a name for screen readers.

use crate::sys::{P, wide};
use crate::Install;
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

type H = isize;
#[repr(C)] #[derive(Clone, Copy, Default)] struct Rect { l: i32, t: i32, r: i32, b: i32 }
#[repr(C)] #[derive(Clone, Copy, Default)] struct Point { x: i32, y: i32 }
#[repr(C)] struct Class { size: u32, style: u32, proc: unsafe extern "system" fn(H, u32, usize, isize) -> isize, a: i32, b: i32, instance: H, icon: H, cursor: H, back: H, menu: *const u16, name: *const u16, small: H }
#[repr(C)] #[derive(Default)] struct Msg { hwnd: H, msg: u32, w: usize, l: isize, time: u32, at: Point, x: u32 }
#[repr(C)] struct Paint { dc: H, erase: i32, rect: Rect, a: i32, b: i32, c: [u8; 32] }
#[repr(C)] struct Monitor { size: u32, all: Rect, work: Rect, flags: u32 }
#[repr(C)] struct Item { a: [u32; 5], hwnd: H, dc: H, rect: Rect, data: usize }
#[repr(C)] struct Track { size: u32, flags: u32, hwnd: H, time: u32 }
#[repr(C)] #[derive(Clone, Copy)] struct Box4 { x: f32, y: f32, w: f32, h: f32 }
#[repr(C)] struct Startup { version: u32, a: usize, b: i32, c: i32 }

#[link(name = "user32")]
unsafe extern "system" {
    fn SetProcessDpiAwarenessContext(c: isize) -> i32;
    fn RegisterClassExW(c: *const Class) -> u16;
    fn CreateWindowExW(ex: u32, class: *const u16, title: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: H, menu: H, instance: H, p: P) -> H;
    fn DefWindowProcW(h: H, m: u32, w: usize, l: isize) -> isize;
    fn GetMessageW(m: *mut Msg, h: H, a: u32, b: u32) -> i32;
    fn TranslateMessage(m: *const Msg) -> i32;
    fn DispatchMessageW(m: *const Msg) -> isize;
    fn PostMessageW(h: H, m: u32, w: usize, l: isize) -> i32;
    fn PostQuitMessage(code: i32);
    fn DestroyWindow(h: H) -> i32;
    fn ShowWindow(h: H, how: i32) -> i32;
    fn SetForegroundWindow(h: H) -> i32;
    fn SetWindowPos(h: H, after: H, x: i32, y: i32, w: i32, t: i32, flags: u32) -> i32;
    fn SetWindowTextW(h: H, s: *const u16) -> i32;
    fn InvalidateRect(h: H, r: *const Rect, erase: i32) -> i32;
    fn BeginPaint(h: H, p: *mut Paint) -> H;
    fn EndPaint(h: H, p: *const Paint) -> i32;
    fn GetClientRect(h: H, r: *mut Rect) -> i32;
    fn GetCursorPos(p: *mut Point) -> i32;
    fn MonitorFromPoint(p: Point, flags: u32) -> H;
    fn GetMonitorInfoW(m: H, i: *mut Monitor) -> i32;
    fn GetDpiForWindow(h: H) -> u32;
    fn LoadCursorW(i: H, name: usize) -> H;
    fn LoadIconW(i: H, name: usize) -> H;
    fn SetCursor(c: H) -> H;
    fn SetTimer(h: H, id: usize, ms: u32, f: usize) -> usize;
    fn KillTimer(h: H, id: usize) -> i32;
    fn TrackMouseEvent(t: *mut Track) -> i32;
    fn SetWindowLongPtrW(h: H, what: i32, v: isize) -> isize;
    fn CallWindowProcW(f: isize, h: H, m: u32, w: usize, l: isize) -> isize;
    fn GetDlgCtrlID(h: H) -> i32;
    fn GetDlgItem(h: H, id: i32) -> H;
    fn GetParent(h: H) -> H;
    fn SetFocus(h: H) -> H;
    fn IsDialogMessageW(h: H, m: *const Msg) -> i32;
    fn RedrawWindow(h: H, r: *const Rect, region: H, flags: u32) -> i32;
}
#[link(name = "kernel32")]
unsafe extern "system" { fn GetModuleHandleW(n: *const u16) -> H; }
#[link(name = "dwmapi")]
unsafe extern "system" { fn DwmSetWindowAttribute(h: H, what: u32, v: *const u32, n: u32) -> i32; }
#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateCompatibleDC(dc: H) -> H;
    fn CreateCompatibleBitmap(dc: H, w: i32, h: i32) -> H;
    fn SelectObject(dc: H, o: H) -> H;
    fn DeleteObject(o: H) -> i32;
    fn DeleteDC(dc: H) -> i32;
    fn BitBlt(to: H, x: i32, y: i32, w: i32, h: i32, from: H, a: i32, b: i32, op: u32) -> i32;
}
#[link(name = "shlwapi")]
unsafe extern "system" { fn SHCreateMemStream(p: *const u8, n: u32) -> P; }
#[link(name = "gdiplus")]
unsafe extern "system" {
    fn GdiplusStartup(t: *mut usize, s: *const Startup, o: P) -> i32;
    fn GdipCreateFromHDC(dc: H, g: *mut P) -> i32;
    fn GdipDeleteGraphics(g: P) -> i32;
    fn GdipSetSmoothingMode(g: P, m: i32) -> i32;
    fn GdipSetInterpolationMode(g: P, m: i32) -> i32;
    fn GdipSetPixelOffsetMode(g: P, m: i32) -> i32;
    fn GdipScaleWorldTransform(g: P, x: f32, y: f32, order: i32) -> i32;
    fn GdipLoadImageFromStream(s: P, i: *mut P) -> i32;
    fn GdipDrawImageRect(g: P, i: P, x: f32, y: f32, w: f32, h: f32) -> i32;
    fn GdipCreateSolidFill(c: u32, b: *mut P) -> i32;
    fn GdipCreateLineBrushFromRect(r: *const Box4, a: u32, b: u32, mode: i32, wrap: i32, out: *mut P) -> i32;
    fn GdipDeleteBrush(b: P) -> i32;
    fn GdipFillRectangle(g: P, b: P, x: f32, y: f32, w: f32, h: f32) -> i32;
    fn GdipCreatePath(mode: i32, p: *mut P) -> i32;
    fn GdipAddPathArc(p: P, x: f32, y: f32, w: f32, h: f32, from: f32, sweep: f32) -> i32;
    fn GdipClosePathFigure(p: P) -> i32;
    fn GdipFillPath(g: P, b: P, p: P) -> i32;
    fn GdipDeletePath(p: P) -> i32;
    fn GdipSetClipPath(g: P, p: P, mode: i32) -> i32;
    fn GdipResetClip(g: P) -> i32;
    fn GdipFillPolygon(g: P, b: P, p: *const [f32; 2], n: i32, mode: i32) -> i32;
    fn GdipCreatePen1(c: u32, w: f32, unit: i32, p: *mut P) -> i32;
    fn GdipDrawPath(g: P, pen: P, p: P) -> i32;
    fn GdipDrawLine(g: P, p: P, x: f32, y: f32, a: f32, b: f32) -> i32;
    fn GdipDeletePen(p: P) -> i32;
    fn GdipNewPrivateFontCollection(c: *mut P) -> i32;
    fn GdipPrivateAddMemoryFont(c: P, p: *const u8, n: i32) -> i32;
    fn GdipCreateFontFamilyFromName(n: *const u16, c: P, f: *mut P) -> i32;
    fn GdipStringFormatGetGenericTypographic(f: *mut P) -> i32;
    fn GdipCloneStringFormat(f: P, out: *mut P) -> i32;
    fn GdipSetStringFormatAlign(f: P, a: i32) -> i32;
    fn GdipSetStringFormatLineAlign(f: P, a: i32) -> i32;
    fn GdipAddPathString(p: P, s: *const u16, n: i32, f: P, style: i32, size: f32, r: *const Box4, form: P) -> i32;
}

/// Another one each time.
const ART: [&[u8]; 12] = [
    include_bytes!("../../assets/riot/art-ahri.jpg"), include_bytes!("../../assets/riot/art-akali.jpg"), include_bytes!("../../assets/riot/art-caitlyn.jpg"), include_bytes!("../../assets/riot/art-ekko.jpg"),
    include_bytes!("../../assets/riot/art-jinx.jpg"), include_bytes!("../../assets/riot/art-katarina.jpg"), include_bytes!("../../assets/riot/art-leesin.jpg"), include_bytes!("../../assets/riot/art-lux.jpg"),
    include_bytes!("../../assets/riot/art-thresh.jpg"), include_bytes!("../../assets/riot/art-vi.jpg"), include_bytes!("../../assets/riot/art-yasuo.jpg"), include_bytes!("../../assets/riot/art-zed.jpg"),
];
const FONTS: [(&str, &[u8]); 3] = [("Barlow", include_bytes!("../../assets/Barlow-Regular.ttf")), ("Barlow Medium", include_bytes!("../../assets/Barlow-Medium.ttf")), ("Barlow SemiBold", include_bytes!("../../assets/Barlow-SemiBold.ttf"))];
const PAGE: u32 = 0xff101214; const CARD: u32 = 0xff1b1d21; const HI: u32 = 0xff34383f; const INK: u32 = 0xfff3f4f5;
const DIM: u32 = 0xffa0a5ab; const LIGHT: u32 = 0xffdfe2e5; const BAD: u32 = 0xffff7b6b;
const W: i32 = 340; const T: i32 = 400;

pub enum Job { Install(Install), Remove(PathBuf) }

#[derive(Clone, Copy)]
enum Step {
    Ask,
    /** `hidden`: the player closed the window while it worked, so it goes on unseen and ends. `closed`: an earlier try closed Locket. */
    Busy { since: Instant, hidden: bool, closed: bool },
    /** `left`: Locket is gone, but League wasn't open to take our runes out of it. */
    Done { left: bool },
    /** `closed`: Locket was closed for this, and there's no new one to open instead. */
    Failed { why: &'static str, closed: bool },
}
impl Step { fn busy(self) -> bool { matches!(self, Step::Busy { .. }) } }
/** The numbers are what Windows knows the buttons by; Esc presses 2 by itself. */
#[derive(Clone, Copy, PartialEq)]
enum Hit { Nothing = 0, Go = 1, Close = 2, Switch = 3 }
const BUTTONS: [(Hit, Box4); 3] = [(Hit::Switch, SWITCH), (Hit::Go, GO), (Hit::Close, CLOSE)]; // As Tab goes.

struct State {
    job: Arc<Job>, step: Step, on: bool, hover: Hit,
    /// Where Tab is, and whether the player uses the keyboard: only then it shows.
    focus: Hit, keys: bool,
    /// What the buttons are called now, for screen readers.
    names: [String; 3],
    /// Locket was open, so once it's installed it opens again by itself.
    reopen: bool,
    working: Option<std::thread::JoinHandle<()>>,
    art: usize, families: [usize; 3], near: usize, middle: usize,
}
static STATE: OnceLock<Mutex<State>> = OnceLock::new();
fn with<R>(f: impl FnOnce(&mut State) -> R) -> R { f(&mut STATE.get().unwrap().lock().unwrap_or_else(|p| p.into_inner())) }

struct Words { title: String, sub: String, switch: Option<(&'static str, &'static str)>, go: &'static str }

fn words(s: &State) -> Words {
    let (job, step, keep) = (&*s.job, s.step, s.on);
    let (ask, done) = (matches!(step, Step::Ask), matches!(step, Step::Done { .. }));
    let w = |title: String, sub: String, switch, go| Words { title, sub, switch, go };
    let mut words = match job {
        Job::Remove(_) => match step {
            Step::Done { left } => w("Removed".into(), if left { "Your Locket rune page stays in League".into() } else if keep { "Your settings are still here".into() } else { String::new() }, None, "Close"),
            _ => w("Remove Locket?".into(), String::new(), Some(("Keep my settings", "Champions and last games too")), if step.busy() { "Removing" } else { "Remove" }),
        },
        Job::Install(i) => {
            let (v, asks) = (&i.payload.version, matches!(step, Step::Ask | Step::Failed { .. }));
            match &i.have {
                None => w("Locket".into(), if ask { "Locket closes and opens again" } else { "Builds that import themselves" }.into(),
                    (!ask).then_some(("Start with League", "Waits in the tray once Windows starts")), if asks { "Install" } else if step.busy() { "Installing" } else { "Open Locket" }),
                Some(h) if i.older() => w(format!("Go back to {v}?"), format!("You have a newer one, {h}"), None, if asks { "Go back" } else if step.busy() { "Going back" } else { "Open Locket" }),
                Some(_) => w(if done { format!("Locket {v}") } else { format!("Update to {v}") }, if done { "Up to date" } else if ask { "Locket closes and opens again" } else { "Your settings stay" }.into(),
                    None, if asks { "Update" } else if step.busy() { "Updating" } else { "Open Locket" }),
            }
        }
    };
    if let Step::Failed { why, .. } = step { words.sub = why.into(); words.go = "Try again" }
    words
}

// Where things are, in the design's own pixels.
const GO: Box4 = Box4 { x: 20., y: 338., w: 300., h: 42. };
const SWITCH: Box4 = Box4 { x: 20., y: 268., w: 300., h: 58. };
const CLOSE: Box4 = Box4 { x: 294., y: 0., w: 46., h: 40. };

fn usable(s: &State, h: Hit) -> bool {
    match h {
        Hit::Nothing => false, Hit::Close => true, Hit::Go => !s.step.busy(),
        // Too late once it's being removed.
        Hit::Switch => words(s).switch.is_some() && !(s.step.busy() && matches!(*s.job, Job::Remove(_))),
    }
}
/// What a screen reader says of a button. The main one also tells what's going on, since that changes with it.
fn name(s: &State, h: Hit) -> String {
    let w = words(s);
    match h {
        Hit::Switch => w.switch.map_or(String::new(), |(what, _)| format!("{what}, {}", if s.on { "on" } else { "off" })),
        Hit::Go => [w.go, w.title.as_str(), w.sub.as_str()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(", "),
        _ => "Close".into(),
    }
}

unsafe fn fill(c: u32, f: impl FnOnce(P)) { unsafe { let mut b = null_mut(); GdipCreateSolidFill(c, &mut b); f(b); GdipDeleteBrush(b); } }
unsafe fn round(b: Box4, r: f32) -> P { unsafe {
    let (mut p, d) = (null_mut(), r * 2.);
    GdipCreatePath(0, &mut p);
    for (x, y, a) in [(b.x, b.y, 180.), (b.x + b.w - d, b.y, 270.), (b.x + b.w - d, b.y + b.h - d, 0.), (b.x, b.y + b.h - d, 90.)] { GdipAddPathArc(p, x, y, d, d, a, 90.); }
    GdipClosePathFigure(p);
    p
} }
unsafe fn card(g: P, b: Box4, r: f32, c: u32) { unsafe { let p = round(b, r); fill(c, |b| { GdipFillPath(g, b, p); }); GdipDeletePath(p); } }

unsafe fn draw(g: P, s: &State) { unsafe {
    let w = words(s);
    let text = |t: &str, family: usize, size: f32, b: Box4, c: u32, middle: bool| {
        // As shapes: GDI+'s own text is ragged on a screen at 100%.
        let (mut p, t) = (null_mut(), wide(t));
        GdipCreatePath(1, &mut p);
        GdipAddPathString(p, t.as_ptr(), -1, s.families[family] as P, 0, size, &b, (if middle { s.middle } else { s.near }) as P);
        fill(c, |brush| { GdipFillPath(g, brush, p); });
        GdipDeletePath(p);
    };
    fill(PAGE, |b| { GdipFillRectangle(g, b, -1., -1., W as f32 + 2., T as f32 + 2.); });
    GdipDrawImageRect(g, s.art as P, 0., 0., W as f32, 270.);
    let (fade, mut b) = (Box4 { x: 0., y: 94., w: W as f32, h: 178. }, null_mut());
    GdipCreateLineBrushFromRect(&fade, PAGE & 0xffffff, PAGE, 1, 3, &mut b);
    GdipFillRectangle(g, b, -1., 95., W as f32 + 2., 176.);
    GdipDeleteBrush(b);

    if s.hover == Hit::Close { fill(0xffc42b1c, |b| { GdipFillRectangle(g, b, CLOSE.x, CLOSE.y, CLOSE.w + 1., CLOSE.h); }); }
    // A dark one under it, so it shows on any picture.
    for (c, w) in [(0x90101214, 3.2), (INK, 1.2)] {
        let mut pen = null_mut();
        GdipCreatePen1(c, w, 0, &mut pen);
        GdipDrawLine(g, pen, 312., 15., 322., 25.); GdipDrawLine(g, pen, 322., 15., 312., 25.);
        GdipDeletePen(pen);
    }

    // From the bottom up, as in the design.
    let mut y = GO.y - 12.;
    if w.switch.is_some() { y = SWITCH.y - 16. }
    if !w.sub.is_empty() { text(&w.sub, 1, 14., Box4 { x: 20., y: y - 18., w: 300., h: 18. }, if matches!(s.step, Step::Failed { .. }) { BAD } else { DIM }, false); y -= 22. }
    let (cx, cy) = (34., y - 16.);
    for (r, c) in [(13.7, INK), (8.7, PAGE), (4.2, INK)] {
        let hex = [(0., -1.), (0.866, -0.5), (0.866, 0.5), (0., 1.), (-0.866, 0.5), (-0.866, -0.5)].map(|(x, y)| [cx + r * x, cy + r * y]);
        fill(c, |b| { GdipFillPolygon(g, b, hex.as_ptr(), 6, 0); });
    }
    text(&w.title, 2, 28., Box4 { x: 58., y: y - 34., w: 280., h: 34. }, INK, false);

    if let Some((name, what)) = w.switch {
        card(g, SWITCH, 10., if s.hover == Hit::Switch { 0xff272a2f } else { CARD });
        text(name, 1, 15., Box4 { x: 32., y: SWITCH.y + 10., w: 230., h: 20. }, INK, false);
        text(what, 1, 13., Box4 { x: 32., y: SWITCH.y + 30., w: 240., h: 17. }, DIM, false);
        let at = Box4 { x: 280., y: SWITCH.y + 21., w: 28., h: 16. };
        card(g, at, 8., if s.on { LIGHT } else { HI });
        card(g, Box4 { x: at.x + if s.on { 14. } else { 2. }, y: at.y + 2., w: 12., h: 12. }, 6., if s.on { PAGE } else { DIM });
    }

    let (removes, busy) = (matches!(*s.job, Job::Remove(_)) && !matches!(s.step, Step::Done { .. }), s.step.busy());
    if let Step::Busy { since, .. } = s.step {
        card(g, GO, 10., CARD);
        // Nobody knows how far it is, only that it takes about a second.
        let done = 0.96 * (1. - (-since.elapsed().as_secs_f32() / 0.55).exp());
        let p = round(GO, 10.);
        GdipSetClipPath(g, p, 0);
        fill(HI, |b| { GdipFillRectangle(g, b, GO.x, GO.y, GO.w * done, GO.h); });
        GdipResetClip(g);
        GdipDeletePath(p);
    } else { card(g, GO, 10., match (removes, s.hover == Hit::Go) { (true, true) => 0xffff9384, (true, false) => BAD, (false, true) => 0xffffffff, (false, false) => LIGHT }) }
    text(w.go, 2, 15., GO, if busy { DIM } else if removes { 0xff1a0d0b } else { 0xff141517 }, true);

    if let (true, Some((_, b))) = (s.keys, BUTTONS.iter().find(|b| b.0 == s.focus)) {
        // Around the button; the one in the corner has no room for that.
        let by = if s.focus == Hit::Close { -4. } else { 3. };
        let (p, mut pen) = (round(Box4 { x: b.x - by, y: b.y - by, w: b.w + 2. * by, h: b.h + 2. * by }, if by > 0. { 12. } else { 6. }), null_mut());
        GdipCreatePen1(INK, 2., 0, &mut pen);
        GdipDrawPath(g, pen, p);
        GdipDeletePen(pen); GdipDeletePath(p);
    }
} }

/// The whole window, of which `to` gets the part from (x, y).
unsafe fn paint(hwnd: H, to: H, x: i32, y: i32, w: i32, h: i32) { unsafe {
    let mut r = Rect::default();
    GetClientRect(hwnd, &mut r);
    let mem = CreateCompatibleDC(to);
    let bitmap = CreateCompatibleBitmap(to, r.r, r.b);
    let before = SelectObject(mem, bitmap);
    let mut g = null_mut();
    GdipCreateFromHDC(mem, &mut g);
    GdipSetSmoothingMode(g, 5); GdipSetInterpolationMode(g, 6); /* bicubic, 7, puts white dots in dark pictures */ GdipSetPixelOffsetMode(g, 4);
    GdipScaleWorldTransform(g, r.r as f32 / W as f32, r.b as f32 / T as f32, 0);
    with(|s| draw(g, s));
    GdipDeleteGraphics(g);
    BitBlt(to, 0, 0, w, h, mem, x, y, 0x00cc0020);
    SelectObject(mem, before); DeleteObject(bitmap); DeleteDC(mem);
} }

fn redraw(hwnd: H) { unsafe { RedrawWindow(hwnd, null(), 0, 0x81); } } // The buttons too.
/// After every change: what the buttons are called, whether the switch is there, and how it all looks.
/// Windows answers these calls by asking for a drawing, so never from inside `with`.
fn refresh(hwnd: H) {
    let now = with(|s| { let new = BUTTONS.map(|b| name(s, b.0)); let old = std::mem::replace(&mut s.names, new.clone()); let there = usable(s, Hit::Switch); if !there && s.focus == Hit::Switch { s.focus = Hit::Go } (new, old, there, s.focus) });
    unsafe {
        for (i, (h, _)) in BUTTONS.iter().enumerate() { if now.0[i] != now.1[i] { SetWindowTextW(GetDlgItem(hwnd, *h as i32), wide(&now.0[i]).as_ptr()); } }
        if now.3 == Hit::Go && !now.2 { SetFocus(GetDlgItem(hwnd, 1)); }
        ShowWindow(GetDlgItem(hwnd, 3), if now.2 { 8 } else { 0 });
    }
    redraw(hwnd);
}
fn place(hwnd: H) {
    let k = unsafe { GetDpiForWindow(hwnd) } as f32 / 96.;
    for (h, b) in BUTTONS { let [x, y, w, t] = [b.x, b.y, b.w, b.h].map(|n| (n * k).round() as i32); unsafe { SetWindowPos(GetDlgItem(hwnd, h as i32), 0, x, y, w, t, 0x14); } }
}

const DONE: u32 = 0x8001;

/// Everything slow, away from the window.
fn work(hwnd: H) {
    let (job, on) = with(|s| {
        let closed = matches!(s.step, Step::Failed { closed: true, .. });
        (s.step, s.hover) = (Step::Busy { since: Instant::now(), hidden: false, closed }, Hit::Nothing);
        (s.job.clone(), s.on)
    });
    refresh(hwnd);
    unsafe { SetTimer(hwnd, 1, 15, 0); }
    let working = std::thread::spawn(move || {
        let was = crate::running();
        let done = match &*job { Job::Install(i) => i.run().map(|()| false), Job::Remove(dir) => crate::remove(dir, on).map(|out| !out) };
        let now = was && !crate::running();
        let hidden = with(|s| {
            let (hidden, before) = match s.step { Step::Busy { hidden, closed, .. } => (hidden, closed), _ => (false, false) };
            s.step = match done { Ok(left) => Step::Done { left }, Err(why) => Step::Failed { why, closed: before || now } };
            if let (Ok(_), Job::Install(Install { have: None, .. })) = (done, &*job) { choose(&job, s.on) }
            hidden
        });
        unsafe { PostMessageW(hwnd, DONE, hidden as usize, 0); }
        if let (Ok(_), Job::Install(i)) = (done, &*job) { i.finish() }
    });
    with(|s| s.working = Some(working));
}
fn choose(job: &Job, on: bool) { if let Job::Install(i) = job { if on != crate::starts() { i.start(on) } } }

fn go(hwnd: H) {
    let (job, step) = with(|s| (s.job.clone(), s.step));
    match (step, &*job) {
        (Step::Busy { .. }, _) => {}
        (Step::Done { .. }, Job::Install(i)) => { i.open(); unsafe { DestroyWindow(hwnd); } }
        (Step::Done { .. }, _) => unsafe { DestroyWindow(hwnd); },
        _ => work(hwnd),
    }
}
fn switch(hwnd: H) {
    with(|s| { s.on = !s.on; if matches!(s.step, Step::Done { .. }) { choose(&s.job, s.on) } });
    refresh(hwnd);
}
fn leave(hwnd: H) {
    with(|s| if let Step::Busy { hidden, .. } = &mut s.step { *hidden = true });
    unsafe { ShowWindow(hwnd, 0); }
    end(hwnd);
}
/// Nothing is left to do here. A Locket that was closed for this opens again, whether it worked or not.
fn end(hwnd: H) {
    let (job, step, reopen) = with(|s| (s.job.clone(), s.step, s.reopen));
    match (step, &*job) {
        (Step::Busy { .. }, _) => return,
        (Step::Ask, Job::Install(i)) => i.forget(),
        (Step::Failed { closed, .. }, Job::Install(i)) => { i.forget(); if closed && !crate::running() { i.open() } }
        (Step::Done { .. }, Job::Install(i)) => if reopen { i.open() },
        (_, Job::Remove(_)) => {}
    }
    unsafe { DestroyWindow(hwnd); }
}
fn hover(hwnd: H, h: Hit) { if with(|s| { let h = if usable(s, h) { h } else { Hit::Nothing }; std::mem::replace(&mut s.hover, h) != h }) { redraw(hwnd) } }
fn press(hwnd: H, h: Hit) {
    if with(|s| usable(s, h)) { match h { Hit::Go => go(hwnd), Hit::Close => leave(hwnd), Hit::Switch => switch(hwnd), Hit::Nothing => {} } }
}
fn button(id: i32) -> Hit { BUTTONS.iter().find(|b| b.0 as i32 == id).map_or(Hit::Nothing, |b| b.0) }

static OLD: OnceLock<isize> = OnceLock::new();
/// Windows' own button, with our mouse and focus.
unsafe extern "system" fn button_events(b: H, m: u32, w: usize, l: isize) -> isize { unsafe {
    let (hwnd, h) = (GetParent(b), button(GetDlgCtrlID(b)));
    match m {
        0x0200 => { hover(hwnd, h); TrackMouseEvent(&mut Track { size: size_of::<Track>() as u32, flags: 2, hwnd: b, time: 0 }); }
        0x02a3 => hover(hwnd, Hit::Nothing),
        0x0020 => { SetCursor(LoadCursorW(0, if with(|s| usable(s, h)) { 32649 } else { 32512 })); return 1 } // The hand.
        0x0201 => with(|s| s.keys = false),
        0x0007 => { with(|s| s.focus = h); redraw(hwnd) }
        0x0014 => return 1, // Nothing to clear first.
        _ => {}
    }
    CallWindowProcW(*OLD.get().unwrap(), b, m, w, l)
} }

unsafe extern "system" fn events(hwnd: H, m: u32, w: usize, l: isize) -> isize { unsafe {
    match m {
        0x000f => { // Paint, at once and not in parts.
            let (mut p, mut r) = (Paint { dc: 0, erase: 0, rect: Rect::default(), a: 0, b: 0, c: [0; 32] }, Rect::default());
            let dc = BeginPaint(hwnd, &mut p);
            GetClientRect(hwnd, &mut r);
            paint(hwnd, dc, 0, 0, r.r, r.b);
            EndPaint(hwnd, &p);
            0
        }
        0x002b => { // A button's part of it.
            let (i, k) = (&*(l as *const Item), GetDpiForWindow(hwnd) as f32 / 96.);
            if let Some((_, b)) = BUTTONS.iter().find(|b| b.0 as i32 == i.a[1] as i32) { paint(hwnd, i.dc, (b.x * k).round() as i32, (b.y * k).round() as i32, i.rect.r, i.rect.b) }
            1
        }
        0x0111 => { if matches!(w >> 16, 0 | 5) { press(hwnd, button((w & 0xffff) as i32)) } 0 } // 5 is the second of two quick clicks.
        0x0007 => { SetFocus(GetDlgItem(hwnd, with(|s| s.focus) as i32)); 0 }
        0x0014 => 1, // Nothing to clear first.
        0x0084 => 2, // What isn't a button moves the window.
        0x0113 => { InvalidateRect(GetDlgItem(hwnd, 1), null(), 0); 0 } // Only the bar moves.
        DONE => {
            KillTimer(hwnd, 1);
            // `w`: the window was closed meanwhile.
            if w != 0 || with(|s| s.reopen && matches!((s.step, &*s.job), (Step::Done { .. }, Job::Install(_)))) { end(hwnd) } else { refresh(hwnd) }
            0
        }
        0x02e0 => { let r = &*(l as *const Rect); SetWindowPos(hwnd, 0, r.l, r.t, r.r - r.l, r.b - r.t, 0x14); place(hwnd); redraw(hwnd); 0 } // On another screen.
        0x0010 => { leave(hwnd); 0 }
        0x0002 => { PostQuitMessage(0); 0 }
        _ => DefWindowProcW(hwnd, m, w, l),
    }
} }

pub fn show(job: Job) {
    // SAFETY: plain Windows calls, with structs and strings that outlive them; pictures and fonts are in the exe itself.
    unsafe {
        SetProcessDpiAwarenessContext(-4);
        let (mut token, mut fonts, mut art, mut generic, mut near, mut middle) = (0, null_mut(), null_mut(), null_mut(), null_mut(), null_mut());
        GdiplusStartup(&mut token, &Startup { version: 1, a: 0, b: 0, c: 0 }, null_mut());
        GdipNewPrivateFontCollection(&mut fonts);
        for (_, f) in FONTS { GdipPrivateAddMemoryFont(fonts, f.as_ptr(), f.len() as i32); }
        let families = FONTS.map(|(name, _)| { let mut f = null_mut(); GdipCreateFontFamilyFromName(wide(name).as_ptr(), fonts, &mut f); f as usize });
        // The clock picks badly, but each hash map gets a seed of its own from Windows.
        let one = std::hash::BuildHasher::hash_one(&std::hash::RandomState::new(), 0) as usize % ART.len();
        GdipLoadImageFromStream(SHCreateMemStream(ART[one].as_ptr(), ART[one].len() as u32), &mut art);
        GdipStringFormatGetGenericTypographic(&mut generic);
        for (f, align) in [(&mut near, 0), (&mut middle, 1)] { GdipCloneStringFormat(generic, f); GdipSetStringFormatAlign(*f, align); GdipSetStringFormatLineAlign(*f, 1); }

        let open = crate::running();
        // Asks only when there's something to say: Locket is open, or this one is older. Else it's at work already.
        let asks = open || match &job { Job::Install(i) => i.older(), Job::Remove(_) => true };
        let on = match &job { Job::Install(_) => crate::starts(), Job::Remove(_) => true };
        let title = wide(match &job { Job::Install(_) => "Locket installer", Job::Remove(_) => "Remove Locket" });
        let job = Arc::new(job);
        STATE.get_or_init(|| Mutex::new(State { job: job.clone(), step: Step::Ask, on, hover: Hit::Nothing, focus: Hit::Go, keys: false, names: Default::default(), reopen: open, working: None, art: art as usize, families, near: near as usize, middle: middle as usize }));

        let (me, name) = (GetModuleHandleW(null()), wide("locket-installer"));
        let icon = LoadIconW(me, 1);
        RegisterClassExW(&Class { size: size_of::<Class>() as u32, style: 0x20003, proc: events, a: 0, b: 0, instance: me, icon, cursor: LoadCursorW(0, 32512), back: 0, menu: null(), name: name.as_ptr(), small: icon });
        // In the middle of the screen the mouse is on. Made there first, so Windows says how big its pixels are.
        let (mut p, mut screen) = (Point::default(), Monitor { size: size_of::<Monitor>() as u32, all: Rect::default(), work: Rect::default(), flags: 0 });
        GetCursorPos(&mut p);
        GetMonitorInfoW(MonitorFromPoint(p, 2), &mut screen);
        let r = screen.work;
        let hwnd = CreateWindowExW(0x40000, name.as_ptr(), title.as_ptr(), 0x820a_0000, r.l, r.t, W, T, 0, 0, me, null_mut());
        if hwnd == 0 { std::process::exit(2) }
        let k = GetDpiForWindow(hwnd) as i32;
        let (w, h) = (W * k / 96, T * k / 96);
        for (what, v) in [(20, 1u32), (33, 2)] { DwmSetWindowAttribute(hwnd, what, &v, 4); } // Dark, and round corners on Windows 11.
        SetWindowPos(hwnd, 0, r.l + (r.r - r.l - w) / 2, r.t + (r.b - r.t - h) / 2, w, h, 0x14);
        SetWindowTextW(hwnd, title.as_ptr());
        for (h, _) in BUTTONS {
            let b = CreateWindowExW(0, wide("BUTTON").as_ptr(), null(), 0x5001_000b, 0, 0, 0, 0, hwnd, h as H, me, null_mut());
            let _ = OLD.set(SetWindowLongPtrW(b, -4, button_events as *const () as isize));
        }
        place(hwnd);
        refresh(hwnd);
        if !asks { work(hwnd) }
        ShowWindow(hwnd, 5);
        SetForegroundWindow(hwnd);
        // While the player reads the question. Whoever clicks first waits for the rest only.
        if asks && matches!(&*job, Job::Install(i) if !i.older()) { std::thread::spawn(move || if let Job::Install(i) = &*job { let _ = i.unpack(); }); }
        let mut m = Msg::default();
        while GetMessageW(&mut m, 0, 0, 0) > 0 {
            if m.msg == 0x0100 {
                if matches!(m.w, 0x09 | 0x25..=0x28) && !with(|s| std::mem::replace(&mut s.keys, true)) { redraw(hwnd) }
                // Windows would press no button at all, as none of these is a dialog's.
                if m.w == 0x0d { if m.l >> 30 & 1 == 0 { press(hwnd, with(|s| s.focus)) } continue }
            }
            if IsDialogMessageW(hwnd, &m) == 0 { TranslateMessage(&m); DispatchMessageW(&m); }
        }
        // The window is gone, but the shortcut may not be there yet.
        if let Some(t) = with(|s| s.working.take()) { let _ = t.join(); }
    }
}
