//! The little Windows needs: a named event that asks the watcher for the window, putting that on top, and eco mode.

use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows_sys::Win32::System::Threading::*;

/// Run by tools/e2e: a Locket of its own on a hidden desktop, which leaves the player's alone.
pub fn test() -> bool { std::env::var_os("LOCKET_TEST").is_some() }
/// What Windows knows the one running Locket by.
pub fn id() -> &'static str { if test() { "locket-test" } else { "locket" } }

fn name() -> Vec<u16> { wide(&format!("Local\\{}-show", id())) }

/// Lives as long as the process; Windows closes it.
#[derive(Clone, Copy)]
pub struct ShowSignal(HANDLE);
// SAFETY: an event handle may be used from any thread.
unsafe impl Send for ShowSignal {}
unsafe impl Sync for ShowSignal {}

impl ShowSignal {
    /// `None` when another watcher already runs.
    pub fn create() -> Option<ShowSignal> {
        // SAFETY: the name is NUL-terminated and outlives the call.
        unsafe {
            let h = CreateEventW(std::ptr::null(), 0, 0, name().as_ptr());
            if h.is_null() { return None }
            // Holding on to another's would keep it there after that one is gone.
            if GetLastError() == ERROR_ALREADY_EXISTS { CloseHandle(h); return None }
            Some(ShowSignal(h))
        }
    }
    pub fn set(&self) { unsafe { SetEvent(self.0); } }
    /// Until the window is wanted, or the installer wants Locket gone: then false.
    pub fn wait(&self) -> bool {
        let quit = quit_event();
        // SAFETY: without the second event only the first is waited for.
        unsafe { WaitForMultipleObjects(if quit.is_null() { 1 } else { 2 }, [self.0, quit].as_ptr(), 0, INFINITE) != 1 }
    }
}

/// The installer sets this to have Locket quit, and sees by it whether one runs, so every Locket keeps
/// it open for as long as it lives. Once set it stays set: the window and the tray may be changing places.
fn quit_event() -> HANDLE {
    let name = wide(&format!("Local\\{}-quit", id()));
    // SAFETY: the name is NUL-terminated and outlives the call.
    unsafe { CreateEventW(std::ptr::null(), 1, 0, name.as_ptr()) }
}

/// Run this when the installer asks Locket to quit.
pub fn on_quit(f: impl FnOnce() + Send + 'static) {
    let quit = quit_event() as usize;
    // SAFETY: an event handle may be used from any thread, and this one is never closed.
    if quit != 0 { std::thread::spawn(move || if unsafe { WaitForSingleObject(quit as HANDLE, INFINITE) } == 0 { f() }); }
}

/// Ask a running watcher for the window; false when none runs.
pub fn show_running_watcher() -> bool {
    // SAFETY: the name is NUL-terminated and outlives the call.
    unsafe {
        let h = OpenEventW(EVENT_MODIFY_STATE, 0, name().as_ptr());
        if h.is_null() { return false }
        let set = SetEvent(h) != 0;
        CloseHandle(h);
        set
    }
}

#[link(name = "user32")]
unsafe extern "system" {
    fn FindWindowExW(parent: isize, after: isize, class: *const u16, title: *const u16) -> isize;
    fn GetWindowThreadProcessId(hwnd: isize, pid: *mut u32) -> u32;
    fn IsWindowVisible(hwnd: isize) -> i32;
    fn SetWindowPos(hwnd: isize, after: isize, x: i32, y: i32, w: i32, h: i32, flags: u32) -> i32;
    fn SystemParametersInfoW(what: u32, n: u32, out: *mut [i32; 4], save: u32) -> i32;
    fn GetDpiForSystem() -> u32;
}

/// What the main screen has room for beside the taskbar, in points.
pub fn screen() -> Option<(f32, f32)> {
    let mut r = [0; 4];
    // SAFETY: 0x30 asks for the work area, which is these four numbers. Both answers count in the same pixels.
    let k = unsafe { if SystemParametersInfoW(0x30, 0, &mut r, 0) == 0 { return None } GetDpiForSystem() } as f32 / 96.0;
    (k > 0.0 && r[2] > r[0] && r[3] > r[1]).then(|| ((r[2] - r[0]) as f32 / k, (r[3] - r[1]) as f32 / k))
}

/// Put our window over the others once it's there, without taking the keyboard from League:
/// opened by itself in champ select, Windows leaves it behind whatever is in front.
pub fn raise() {
    std::thread::spawn(|| for _ in 0..30 {
        if let Some(h) = ours() {
            // SAFETY: Windows checks the handle. -1 is "always on top" and -2 ends that, which leaves it first
            // of the usual ones. 0x4013: keep size and place, don't activate, don't wait.
            unsafe { SetWindowPos(h, -1, 0, 0, 0, 0, 0x4013); SetWindowPos(h, -2, 0, 0, 0, 0, 0x4013); }
            return
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    });
}

/// This process's window, once it's shown.
fn ours() -> Option<isize> {
    let (class, mut h) = (wide("RuneWindow"), 0);
    // SAFETY: the class is NUL-terminated and outlives the calls, and Windows checks the handles.
    unsafe { loop {
        h = FindWindowExW(0, h, class.as_ptr(), std::ptr::null());
        if h == 0 { return None }
        let mut pid = 0;
        GetWindowThreadProcessId(h, &mut pid);
        if pid == GetCurrentProcessId() && IsWindowVisible(h) != 0 { return Some(h) }
    } }
}

#[link(name = "advapi32")]
unsafe extern "system" {
    // By hand, because windows-sys has these behind another feature, which would rebuild everything.
    fn RegSetKeyValueW(key: isize, sub: *const u16, name: *const u16, kind: u32, data: *const u16, bytes: u32) -> u32;
    fn RegDeleteKeyValueW(key: isize, sub: *const u16, name: *const u16) -> u32;
    fn RegGetValueW(key: isize, sub: *const u16, name: *const u16, flags: u32, kind: *mut u32, data: *mut u16, bytes: *mut u32) -> u32;
}

const USER: isize = 0x8000_0001_u32 as i32 as isize; // HKEY_CURRENT_USER
const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
/// Test runs keep their startup flag under their own key so they never touch Windows' Run list.
fn run_key() -> &'static str { if test() { "Software\\locket-test" } else { RUN } }
fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

/// Whether Windows starts this exe, and not one that has since moved.
pub fn starts_with_windows() -> bool { command().is_some_and(|c| started(run_key(), id()).as_deref() == Some(c.as_str())) }

/// Start in the tray when the user logs in, or no longer.
pub fn start_with_windows(on: bool) -> bool { let c = command(); if on { c.is_some_and(|c| start(run_key(), id(), Some(&c))) } else { start(run_key(), id(), None) } }

/// After an update the new file is often somewhere else. Windows then starts the one opened last, not the old one.
pub fn keep_starting() { if !test() && !cfg!(debug_assertions) && started(RUN, id()).is_some() && !starts_with_windows() { start_with_windows(true); } }

fn command() -> Option<String> { Some(format!("\"{}\" --tray", std::env::current_exe().ok()?.display())) }

fn started(key: &str, name: &str) -> Option<String> {
    let (key, name, mut buf) = (wide(key), wide(name), vec![0u16; 1024]);
    let mut bytes = 2048;
    // SAFETY: the strings are NUL-terminated, and `bytes` is the size of `buf`. 2 means "only text".
    let ok = unsafe { RegGetValueW(USER, key.as_ptr(), name.as_ptr(), 2, std::ptr::null_mut(), buf.as_mut_ptr(), &mut bytes) } == 0;
    ok.then(|| String::from_utf16_lossy(&buf[..(bytes as usize / 2).saturating_sub(1)]))
}

fn start(key: &str, name: &str, command: Option<&str>) -> bool {
    let (key, name, command) = (wide(key), wide(name), command.map(wide));
    // SAFETY: the strings are NUL-terminated and outlive the call. 1 is text; 2 is "there was none", which is fine.
    unsafe { match command {
        Some(c) => RegSetKeyValueW(USER, key.as_ptr(), name.as_ptr(), 1, c.as_ptr(), c.len() as u32 * 2) == 0,
        None => matches!(RegDeleteKeyValueW(USER, key.as_ptr(), name.as_ptr()), 0 | 2),
    } }
}

#[link(name = "ntdll")]
unsafe extern "system" { fn RtlGetVersion(info: *mut [u32; 69]) -> i32; }

/// `10.0.26200`: what Windows really is, which it doesn't tell every program that asks the usual way.
pub fn version() -> String {
    let mut v = [0; 69];
    v[0] = size_of_val(&v) as u32;
    // SAFETY: OSVERSIONINFOW is five numbers and 128 letters of two bytes, 276 bytes in all, and starts with its size.
    unsafe { RtlGetVersion(&mut v); }
    format!("{}.{}.{}", v[1], v[2], v[3])
}

/// Below-normal priority and efficiency mode, so the game always goes first, or back to how Windows usually runs a program.
pub fn eco(on: bool) {
    let s = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: if on { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 },
        StateMask: if on { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 },
    };
    // SAFETY: `s` is the struct this class takes, with its size.
    unsafe {
        SetPriorityClass(GetCurrentProcess(), if on { BELOW_NORMAL_PRIORITY_CLASS } else { NORMAL_PRIORITY_CLASS });
        SetProcessInformation(GetCurrentProcess(), ProcessPowerThrottling, (&raw const s).cast(), size_of_val(&s) as u32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starting_with_windows_can_be_switched_on_and_off() {
        // A key of its own, so the test never changes what this PC starts.
        let (key, name) = ("Software\\locket-test", "run");
        assert!(start(key, name, Some("\"C:\\Program Files\\locket.exe\" --tray")));
        assert_eq!(started(key, name).as_deref(), Some("\"C:\\Program Files\\locket.exe\" --tray"));
        assert!(start(key, name, None) && start(key, name, None), "off twice is fine");
        assert_eq!(started(key, name), None);
        assert_eq!(run_key(), if test() { "Software\\locket-test" } else { RUN });
        assert!(version().starts_with("10.0."), "{}", version());
        assert!(screen().is_none_or(|(w, h)| w > 300.0 && h > 300.0), "{:?}", screen());
    }
}
