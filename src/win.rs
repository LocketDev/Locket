//! The little Windows needs: a named event that asks the watcher for the window, and eco mode.

use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows_sys::Win32::System::Threading::*;

fn name() -> Vec<u16> { "Local\\hexlite-show\0".encode_utf16().collect() }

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
            (!h.is_null() && GetLastError() != ERROR_ALREADY_EXISTS).then_some(ShowSignal(h))
        }
    }
    pub fn set(&self) { unsafe { SetEvent(self.0); } }
    pub fn wait(&self) { unsafe { WaitForSingleObject(self.0, INFINITE); } }
}

/// Ask a running watcher for the window; false when none runs.
pub fn show_running_watcher() -> bool {
    // SAFETY: the name is NUL-terminated and outlives the call.
    unsafe {
        let h = OpenEventW(EVENT_MODIFY_STATE, 0, name().as_ptr());
        !h.is_null() && SetEvent(h) != 0
    }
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
fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

/// Whether Windows starts this exe, and not one that has since moved.
#[allow(dead_code)]
pub fn starts_with_windows() -> bool { command().is_some_and(|c| started(RUN, "hexlite").as_deref() == Some(c.as_str())) }

/// Start in the tray when the user logs in, or no longer.
#[allow(dead_code)]
pub fn start_with_windows(on: bool) -> bool { let c = command(); if on { c.is_some_and(|c| start(RUN, "hexlite", Some(&c))) } else { start(RUN, "hexlite", None) } }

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

/// Below-normal priority and efficiency mode: the game always goes first.
pub fn eco() {
    let s = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        StateMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
    };
    // SAFETY: `s` is the struct this class takes, with its size.
    unsafe {
        SetPriorityClass(GetCurrentProcess(), BELOW_NORMAL_PRIORITY_CLASS);
        SetProcessInformation(GetCurrentProcess(), ProcessPowerThrottling, (&raw const s).cast(), size_of_val(&s) as u32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starting_with_windows_can_be_switched_on_and_off() {
        // A key of its own, so the test never changes what this PC starts.
        let (key, name) = ("Software\\hexlite-test", "run");
        assert!(start(key, name, Some("\"C:\\Program Files\\hexlite.exe\" --tray")));
        assert_eq!(started(key, name).as_deref(), Some("\"C:\\Program Files\\hexlite.exe\" --tray"));
        assert!(start(key, name, None) && start(key, name, None), "off twice is fine");
        assert_eq!(started(key, name), None);
    }
}
