//! What the installer needs of Windows: the registry, an event, a shortcut, and the unpacker every Windows since 8 has.
//! Declared by hand, because windows-sys has these behind more features, which would rebuild everything.

use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};

pub type P = *mut c_void;
type Id = [u8; 16];

#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegSetKeyValueW(key: isize, sub: *const u16, name: *const u16, kind: u32, data: *const c_void, bytes: u32) -> u32;
    fn RegDeleteKeyValueW(key: isize, sub: *const u16, name: *const u16) -> u32;
    fn RegDeleteTreeW(key: isize, sub: *const u16) -> u32;
    fn RegGetValueW(key: isize, sub: *const u16, name: *const u16, flags: u32, kind: *mut u32, data: *mut u16, bytes: *mut u32) -> u32;
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn OpenEventW(access: u32, inherit: i32, name: *const u16) -> P;
    fn SetEvent(h: P) -> i32;
    fn CloseHandle(h: P) -> i32;
    fn SetHandleInformation(h: P, what: u32, on: u32) -> i32;
}
#[link(name = "cabinet")]
unsafe extern "system" {
    fn CreateDecompressor(kind: u32, memory: *const c_void, h: *mut P) -> i32;
    fn Decompress(h: P, from: *const u8, n: usize, to: *mut u8, room: usize, got: *mut usize) -> i32;
    fn CloseDecompressor(h: P) -> i32;
}
#[link(name = "ole32")]
unsafe extern "system" {
    fn CoInitializeEx(reserved: *const c_void, how: u32) -> i32;
    fn CoCreateInstance(class: *const Id, outer: P, context: u32, what: *const Id, out: *mut P) -> i32;
    fn CoTaskMemFree(p: *mut u16);
}
#[link(name = "shell32")]
unsafe extern "system" {
    fn SHGetKnownFolderPath(id: *const Id, flags: u32, token: P, out: *mut *mut u16) -> i32;
    fn SHChangeNotify(what: i32, how: u32, a: *const c_void, b: *const c_void);
}
#[link(name = "user32")]
unsafe extern "system" { fn AllowSetForegroundWindow(pid: u32) -> i32; }

const USER: isize = 0x8000_0001_u32 as i32 as isize; // HKEY_CURRENT_USER
pub fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

pub fn read(key: &str, name: &str) -> Option<String> {
    let (key, name, mut buf, mut bytes) = (wide(key), wide(name), vec![0u16; 1024], 2048);
    // SAFETY: the strings are NUL-terminated, and `bytes` is the size of `buf`. 2 means "only text".
    let ok = unsafe { RegGetValueW(USER, key.as_ptr(), name.as_ptr(), 2, null_mut(), buf.as_mut_ptr(), &mut bytes) } == 0;
    ok.then(|| String::from_utf16_lossy(&buf[..(bytes as usize / 2).saturating_sub(1)])).filter(|s| !s.is_empty())
}
pub fn write(key: &str, name: &str, value: &str) {
    let (key, name, value) = (wide(key), wide(name), wide(value));
    // SAFETY: the strings are NUL-terminated and outlive the call. 1 is text.
    unsafe { RegSetKeyValueW(USER, key.as_ptr(), name.as_ptr(), 1, value.as_ptr().cast(), value.len() as u32 * 2); }
}
pub fn write_number(key: &str, name: &str, value: u32) {
    let (key, name) = (wide(key), wide(name));
    // SAFETY: as above. 4 is a number of four bytes.
    unsafe { RegSetKeyValueW(USER, key.as_ptr(), name.as_ptr(), 4, (&raw const value).cast(), 4); }
}
pub fn erase(key: &str, name: &str) { let (key, name) = (wide(key), wide(name)); unsafe { RegDeleteKeyValueW(USER, key.as_ptr(), name.as_ptr()); } }
pub fn erase_key(key: &str) { let key = wide(key); unsafe { RegDeleteTreeW(USER, key.as_ptr()); } }

/// Whether this event is there, and sets it if asked to.
pub fn event(name: &str, set: bool) -> bool {
    let name = wide(name);
    // SAFETY: the name is NUL-terminated and outlives the call. 2 is the right to set it.
    unsafe {
        let h = OpenEventW(2, 0, name.as_ptr());
        if h.is_null() { return false }
        if set { SetEvent(h); }
        CloseHandle(h);
        true
    }
}

/// LZMS: as small as LZMA and three times as fast. Nothing when it doesn't come to exactly `size` bytes.
pub fn unpack(packed: &[u8], size: usize) -> Option<Vec<u8>> {
    let (mut raw, mut h, mut got) = (vec![0; size], null_mut(), 0);
    // SAFETY: the lengths are those of the buffers.
    unsafe {
        if CreateDecompressor(5, null(), &mut h) == 0 { return None }
        let ok = Decompress(h, packed.as_ptr(), packed.len(), raw.as_mut_ptr(), size, &mut got);
        CloseDecompressor(h);
        (ok != 0 && got == size).then_some(raw)
    }
}

/// The programs started from here get this handle too.
pub fn pass_on(h: P) { unsafe { SetHandleInformation(h, 1, 1); } }

/// Windows only lets the program in front pass that on.
pub fn let_it_come_forward() { unsafe { AllowSetForegroundWindow(u32::MAX); } }

const fn id(a: u32, b: u16, c: u16, d: [u8; 8]) -> Id {
    let (a, b, c) = (a.to_le_bytes(), b.to_le_bytes(), c.to_le_bytes());
    [a[0], a[1], a[2], a[3], b[0], b[1], c[0], c[1], d[0], d[1], d[2], d[3], d[4], d[5], d[6], d[7]]
}
const OLE: [u8; 8] = [0xc0, 0, 0, 0, 0, 0, 0, 0x46];

/// The Start menu's programs, wherever this account keeps them.
pub fn programs() -> Option<PathBuf> {
    let (want, mut p) = (id(0xa77f5d77, 0x2e2b, 0x44c3, [0xa6, 0xa2, 0xab, 0xa6, 0x01, 0x05, 0x4a, 0x51]), null_mut());
    // SAFETY: Windows gives text that ends in a NUL, and it's ours to free.
    unsafe {
        if SHGetKnownFolderPath(&want, 0, null_mut(), &mut p) != 0 { return None }
        let n = (0..).take_while(|&i| *p.add(i) != 0).count();
        let path = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
        CoTaskMemFree(p);
        Some(path.into())
    }
}

/// Windows keeps showing the icon it saved of an older hexlite until it's told: these files changed, and so did icons.
pub fn new_icon(files: [&Path; 2]) {
    // SAFETY: the paths are NUL-terminated and outlive the calls, which wait (0x1000) until Windows has them.
    unsafe {
        for f in files { let f = wide(&f.display().to_string()); SHChangeNotify(0x2000, 0x1005, f.as_ptr().cast(), null()); }
        SHChangeNotify(0x0800_0000, 0x1000, null(), null());
    }
}

pub fn shortcut(at: &Path, to: &Path, args: &str) {
    let (at, to, args) = (wide(&at.display().to_string()), wide(&to.display().to_string()), wide(args));
    // SAFETY: the numbers are the places of these methods in IShellLinkW and IPersistFile, which never change.
    unsafe {
        let method = |o: P, n: usize| *(*o.cast::<*const usize>()).add(n);
        let text = |o: P, n: usize, s: &[u16]| std::mem::transmute::<usize, unsafe extern "system" fn(P, *const u16) -> i32>(method(o, n))(o, s.as_ptr());
        let release = |o: P| { std::mem::transmute::<usize, unsafe extern "system" fn(P) -> u32>(method(o, 2))(o); };
        CoInitializeEx(null(), 2);
        let (mut link, mut file) = (null_mut(), null_mut());
        if CoCreateInstance(&id(0x21401, 0, 0, OLE), null_mut(), 1, &id(0x214f9, 0, 0, OLE), &mut link) != 0 { return }
        text(link, 20, &to); text(link, 11, &args);
        if std::mem::transmute::<usize, unsafe extern "system" fn(P, *const Id, *mut P) -> i32>(method(link, 0))(link, &id(0x10b, 0, 0, OLE), &mut file) == 0 {
            std::mem::transmute::<usize, unsafe extern "system" fn(P, *const u16, i32) -> i32>(method(file, 6))(file, at.as_ptr(), 1);
            release(file);
        }
        release(link);
    }
}
