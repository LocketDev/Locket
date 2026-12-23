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
