//! What players download: this small program with Locket packed behind it (tools/pack.ps1). It starts installing as
//! its window shows, so there's nothing to wait for by the time the player has read it. The same program without
//! Locket behind it is the uninstaller. For this Windows account only, so Windows never asks for an administrator.
//!
//!   locket.exe [/S [/OPEN]] [/D=folder]    /S asks nothing: 0 done, 2 failed, 3 a newer one is there already.
//!                                          With /OPEN Locket opens after it: that's how the app updates itself
//!   Uninstall.exe [/S]                     /S keeps the settings, and ends once Locket is off: 0 done, 2 failed
//!
//! It never stops programs by name: it's called locket.exe itself. LOCKET_TEST gives it other names throughout, as in win.rs.

#![windows_subsystem = "windows"]

mod sys;
mod window;

use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle, process::CommandExt};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub type Done = Result<(), &'static str>;

fn test() -> bool { std::env::var_os("LOCKET_TEST").is_some() }
pub fn app() -> &'static str { if test() { "locket-test" } else { "locket" } }
/// What Windows' list of apps shows: the brand for players, and the test copy's own name.
fn name() -> &'static str { if test() { "locket-test" } else { "Locket" } }
/// The settings, and Locket itself unless the player once put it somewhere else.
fn home() -> PathBuf { std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join(app()) }
fn own_key() -> String { format!("Software\\{}", app()) }
fn list_key() -> String { format!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\{}", app()) }
const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

/// What tools/pack.ps1 puts behind this program: Locket, then how long it is packed and unpacked, its version and a mark.
pub struct Payload { packed: Vec<u8>, raw: usize, bare: Vec<u8>, pub version: String }

fn payload(mut exe: Vec<u8>) -> Option<Payload> {
    let end = exe.len().checked_sub(40)?;
    let foot = exe[end..].to_vec();
    if &foot[32..] != b"LOCKET01" { return None }
    let n = |at: usize| u64::from_le_bytes(foot[at..at + 8].try_into().unwrap()) as usize;
    let packed = exe.get(end.checked_sub(n(0))?..end)?.to_vec();
    let version = String::from_utf8(foot[16..32].to_vec()).ok()?.trim_end_matches('\0').to_string();
    exe.truncate(end - n(0));
    Some(Payload { packed, raw: n(8), bare: exe, version })
}

fn parts(v: &str) -> Vec<u32> { v.split('.').map(|p| p.parse().unwrap_or(0)).collect() }

pub struct Install { pub payload: Payload, pub dir: PathBuf, /** The version that's there now. */ pub have: Option<String>, unpacked: Mutex<bool> }

impl Install {
    fn new(payload: Payload, dir: Option<PathBuf>) -> Install {
        let dir = dir.or_else(|| sys::read(&own_key(), "InstallDir").map(PathBuf::from)).unwrap_or_else(home);
        let have = sys::read(&list_key(), "DisplayVersion").filter(|_| dir.join("locket.exe").exists());
        Install { payload, dir, have, unpacked: Mutex::new(false) }
    }
    pub fn older(&self) -> bool { self.have.as_ref().is_some_and(|h| parts(h) > parts(&self.payload.version)) }

    /// locket.new beside the old one, which may still be running. Once is enough.
    pub fn unpack(&self) -> Done {
        const FULL: &str = "Can't write there. Is the disk full?";
        let mut there = self.unpacked.lock().unwrap_or_else(|p| p.into_inner());
        if *there { return Ok(()) }
        let raw = sys::unpack(&self.payload.packed, self.payload.raw).ok_or("The download is broken. Get it again")?;
        std::fs::create_dir_all(&self.dir).and_then(|()| std::fs::write(self.dir.join("locket.new"), raw)).map_err(|_| FULL)?;
        *there = true;
        Ok(())
    }
    /// The player thought better of it.
    pub fn forget(&self) {
        let mut there = self.unpacked.lock().unwrap_or_else(|p| p.into_inner());
        if std::mem::take(&mut *there) { let _ = std::fs::remove_file(self.dir.join("locket.new")); let _ = std::fs::remove_dir(&self.dir); }
    }

    pub fn run(&self) -> Done {
        self.unpack()?;
        close()?;
        let exe = self.dir.join("locket.exe");
        // Windows holds the old file a moment longer than its program runs. This way there is always a whole Locket.
        patiently(|| std::fs::rename(self.dir.join("locket.new"), &exe).is_ok()).then_some(()).ok_or("Windows still holds the old one")?;
        *self.unpacked.lock().unwrap_or_else(|p| p.into_inner()) = false;
        let off = self.dir.join("Uninstall.exe");
        patiently(|| std::fs::write(&off, &self.payload.bare).is_ok()).then_some(()).ok_or("Can't write the uninstaller")?;
        let (list, at, off) = (list_key(), self.dir.display().to_string(), off.display());
        sys::write(&own_key(), "InstallDir", &at);
        for (name, value) in [("DisplayName", name()), ("DisplayVersion", &self.payload.version), ("Publisher", "Locket"), ("InstallLocation", &at),
            ("DisplayIcon", &format!("\"{}\"", exe.display())), ("UninstallString", &format!("\"{off}\"")), ("QuietUninstallString", &format!("\"{off}\" /S"))] { sys::write(&list, name, value); }
        for (name, value) in [("EstimatedSize", self.payload.raw as u32 / 1024), ("NoModify", 1), ("NoRepair", 1)] { sys::write_number(&list, name, value); }
        // On is on, wherever Locket is now.
        if starts() { self.start(true) }
        Ok(())
    }
    /// The slowest part, up to a second, so it comes after Locket can be opened: Windows opens the new exe for it, and
    /// the antivirus reads all of it. Read by then, Locket opens that much faster.
    pub fn finish(&self) { if let Some(to) = shortcut() { let exe = self.dir.join("locket.exe"); sys::shortcut(&to, &exe, "--open"); sys::new_icon([&exe, &to]); } }
    pub fn start(&self, on: bool) {
        if on { sys::write(RUN, app(), &format!("\"{}\" --tray", self.dir.join("locket.exe").display())) } else { sys::erase(RUN, app()) }
    }
    pub fn open(&self) { sys::let_it_come_forward(); let _ = std::process::Command::new(self.dir.join("locket.exe")).arg("--open").current_dir(&self.dir).spawn(); }
}

fn shortcut() -> Option<PathBuf> { Some(sys::programs()?.join(format!("{}.lnk", app()))) }

/// Whether Locket starts with Windows now.
pub fn starts() -> bool { sys::read(RUN, app()).is_some() }

/// Tries for up to 5 seconds.
fn patiently(mut f: impl FnMut() -> bool) -> bool {
    let from = Instant::now();
    loop { if f() { return true } if from.elapsed() > Duration::from_secs(5) { return false } std::thread::sleep(Duration::from_millis(15)) }
}

/// Locket holds this event open for as long as it runs, and quits when it's set: see win.rs.
fn quit_event() -> String { format!("Local\\{}-quit", app()) }
pub fn running() -> bool { sys::event(&quit_event(), false) }
fn close() -> Done {
    sys::event(&quit_event(), true);
    (patiently(|| !running()) || patiently(|| !running())).then_some(()).ok_or("Quit Locket from the tray first")
}

const NO_WINDOW: u32 = 0x0800_0000;

/// Locket itself takes its rune page and item sets out of League, as this program can't talk to it. False when
/// League isn't open: then they stay.
fn forget(dir: &Path) -> bool {
    let Ok(mut p) = std::process::Command::new(dir.join("locket.exe")).arg("--forget").creation_flags(NO_WINDOW).spawn() else { return false };
    let from = Instant::now();
    loop {
        if let Ok(Some(code)) = p.try_wait() { return code.success() }
        if from.elapsed() > Duration::from_secs(10) { let _ = p.kill(); let _ = p.wait(); return false }
        std::thread::sleep(Duration::from_millis(15));
    }
}

/// Takes Locket off this PC, and says whether it's out of League too. What the player made stays, unless they say so:
/// people also uninstall to fix something.
pub fn remove(dir: &Path, keep: bool) -> Result<bool, &'static str> {
    close()?;
    let out = forget(dir);
    // Only ever our own files: the folder may be one the player picked.
    let off = |file: PathBuf| patiently(|| std::fs::remove_file(&file).is_ok() || !file.exists()).then_some(()).ok_or("Windows still holds Locket");
    for file in [dir.join("locket.exe"), dir.join("locket.new"), home().join("locket-update.exe")] { off(file)? }
    sys::erase(RUN, app());
    if let Some(to) = shortcut() { let _ = std::fs::remove_file(to); }
    sys::erase_key(&own_key());
    sys::erase_key(&list_key());
    // Last: with /S it runs until the entry above is gone.
    off(dir.join("Uninstall.exe"))?;
    if !keep { let _ = std::fs::remove_dir_all(home()); }
    let _ = std::fs::remove_dir(dir); // Only goes when it's empty.
    Ok(out)
}

/// Windows deletes a file opened like this once nobody has it open. But it can't while the program in it runs, so the
/// last to have it open must be another one: Windows' own ping, which ends by itself. Handles go from parent to child.
fn delete_after(exe: &Path) -> Option<std::fs::File> {
    let f = std::fs::OpenOptions::new().read(true).share_mode(5).custom_flags(0x0400_0000).open(exe).ok()?;
    sys::pass_on(f.as_raw_handle());
    Some(f)
}
fn outlive() {
    let ping = std::env::var_os("SystemRoot").map_or_else(|| "C:\\Windows".into(), PathBuf::from).join("System32\\ping.exe");
    let _ = std::process::Command::new(ping).args(["-n", "3", "127.0.0.1"]).creation_flags(NO_WINDOW).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let silent = args.iter().any(|a| a.eq_ignore_ascii_case("/s"));
    let Ok(me) = std::env::current_exe() else { std::process::exit(2) };
    let end = |done: Done| std::process::exit(if done.is_ok() { 0 } else { 2 });
    sweep();
    if let Some(at) = args.iter().position(|a| a == "--remove") {
        let Some(dir) = args.get(at + 1).map(PathBuf::from) else { std::process::exit(2) };
        let done = if silent { remove(&dir, true).map(|_| ()) } else { window::show(window::Job::Remove(dir)); Ok(()) };
        outlive();
        end(done)
    } else if let Some(payload) = std::fs::read(&me).ok().and_then(payload) {
        let to = Install::new(payload, args.iter().find_map(|a| a.strip_prefix("/D=")).map(PathBuf::from));
        if !silent { window::show(window::Job::Install(to)) } else if to.older() { std::process::exit(3) } else {
            let done = to.run();
            // Also when it failed: the old one was closed for this.
            if args.iter().any(|a| a.eq_ignore_ascii_case("/open")) && !running() { to.open() }
            end(done.map(|()| to.finish()))
        }
    } else if me.file_stem().is_some_and(|n| n.eq_ignore_ascii_case("uninstall")) {
        // Windows locks a program that runs, and this one is in the folder it has to empty: a copy does the work.
        let (temp, dir) = (std::env::temp_dir(), me.parent().unwrap_or(Path::new("")));
        let copy = temp.join(format!("{}-uninstall-{}.exe", app(), std::process::id()));
        sys::let_it_come_forward();
        let copied = std::fs::copy(&me, &copy);
        let _held = delete_after(&copy);
        let went = copied.and_then(|_| std::process::Command::new(&copy).arg("--remove").arg(dir).args(silent.then_some("/S")).current_dir(&temp).spawn());
        let Ok(mut p) = went else { std::process::exit(2) };
        // winget looks whether Locket is gone as soon as this ends. Not until the copy ends: that one waits for this file.
        while silent && sys::read(&list_key(), "DisplayVersion").is_some() {
            match p.try_wait() { Ok(None) => std::thread::sleep(Duration::from_millis(15)), Ok(Some(code)) => std::process::exit(code.code().unwrap_or(2)), Err(_) => std::process::exit(2) }
        }
        end(Ok(()))
    } else { std::process::exit(2) } // Straight from the build, with nothing behind it.
}

/// Copies that did the uninstalling and are still there, as when the PC was switched off. One that runs can't be deleted.
fn sweep() {
    for f in std::fs::read_dir(std::env::temp_dir()).into_iter().flatten().flatten() {
        let name = f.file_name().to_string_lossy().into_owned();
        if name.strip_prefix(app()).is_some_and(|n| n.starts_with("-uninstall-") && n.ends_with(".exe")) { let _ = std::fs::remove_file(f.path()); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locket_is_found_behind_the_installer_and_nothing_else_is() {
        let mut exe = b"MZ stub".to_vec();
        assert!(payload(exe.clone()).is_none() && payload(vec![]).is_none());
        exe.extend(b"packed");
        exe.extend(6u64.to_le_bytes()); exe.extend(99u64.to_le_bytes());
        exe.extend(b"0.10.0\0\0\0\0\0\0\0\0\0\0"); exe.extend(b"LOCKET01");
        let p = payload(exe.clone()).unwrap();
        assert_eq!((&p.packed[..], p.raw, &p.bare[..], p.version.as_str()), (&b"packed"[..], 99, &b"MZ stub"[..], "0.10.0"));
        let at = exe.len() - 40;
        exe[at] = 200; // Half a download: longer than the file is.
        assert!(payload(exe).is_none());
    }

    #[test]
    fn versions_are_numbers() { assert!(parts("0.10.0") > parts("0.9.9") && parts("0.1.0") == parts("0.1.0")); }

    #[test]
    fn a_broken_download_is_noticed() { assert!(sys::unpack(b"not packed at all", 1000).is_none()); }
}
