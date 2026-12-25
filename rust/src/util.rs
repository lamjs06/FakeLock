use std::path::PathBuf;
use windows::{core::*, Win32::Foundation::*, Win32::Storage::FileSystem::*, Win32::System::Threading::*};
/// folder with style.json, password.txt, face.dat: beside the exe when installed, else the installed copy
pub fn data_dir() -> PathBuf {
    static D: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    D.get_or_init(|| {
        if let Ok(d) = std::env::var("FAKELOCK_DATA") { return d.into(); }
        let e = std::env::current_exe().unwrap_or_default(); let d = e.parent().map(|p| p.to_path_buf()).unwrap_or_default();
        if d.join("style.json").exists() { d } else { PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default()).join("FakeLock") }
    }).clone()
}
/// agent state lives in the user folder: apps like Claude get a private copy of AppData, and their hooks would write into that
pub fn agents_dir() -> PathBuf { PathBuf::from(std::env::var("USERPROFILE").unwrap_or_default()).join(".fakelock").join("agents") }
pub fn log(s: &str) {
    use std::io::Write;
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() }; let p = data_dir().join("log-rust.txt");
    if std::fs::metadata(&p).map_or(false, |m| m.len() > 1_000_000) { let _ = std::fs::rename(&p, data_dir().join("log-rust.old.txt")); }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) { /* one write for the whole line: threads do not mix */ let _ = f.write_all(format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03} {s}\n", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, t.wMilliseconds).as_bytes()); }
}
/// one copy only: the name is ours, or None if another copy holds it. After a restart the stopped copy can hold it for some more seconds
pub fn alone(name: PCWSTR, secs: u64) -> Option<HANDLE> { unsafe { let t = std::time::Instant::now(); loop { if let Ok(m) = CreateMutexW(None, true, name) { if GetLastError() != ERROR_ALREADY_EXISTS { return Some(m); } let _ = CloseHandle(m); } /* an error: a copy with more rights holds it */ if t.elapsed().as_secs() >= secs { return None; } std::thread::sleep(std::time::Duration::from_millis(200)); } } }
#[cfg(test)]
#[test] fn the_new_copy_waits_for_the_old_one() { let n = HSTRING::from(format!("Local\\PlayIslandTest{}", std::process::id())); let p = PCWSTR(n.as_ptr()); let a = alone(p, 0).unwrap(); assert!(alone(p, 0).is_none()); let h = a.0 as isize; std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_millis(500)); unsafe { let _ = CloseHandle(HANDLE(h as _)); } }); let b = alone(p, 5); assert!(b.is_some()); unsafe { let _ = CloseHandle(b.unwrap()); }
    // a name that is taken by something else gives an error and no handle: that is no success
    let e = unsafe { CreateEventW(None, false, false, p) }.unwrap(); assert!(alone(p, 0).is_none()); unsafe { let _ = CloseHandle(e); } }
pub fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
pub fn read_json(p: &std::path::Path) -> Option<serde_json::Value> { serde_json::from_str(std::fs::read_to_string(p).ok()?.trim_start_matches('\u{feff}')).ok() }
/// a changed folder calls `f`; the thread sleeps in the kernel until then
pub fn watch_dir(dir: PathBuf, subtree: bool, settle_ms: u64, mut f: impl FnMut() + Send + 'static) {
    small_thread("watch", move || unsafe {
        let Ok(h) = FindFirstChangeNotificationW(&HSTRING::from(dir.as_path()), subtree, FILE_NOTIFY_CHANGE_LAST_WRITE | FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_SIZE) else { return };
        loop { if WaitForSingleObject(h, INFINITE) != WAIT_OBJECT_0 { return; } if settle_ms > 0 { std::thread::sleep(std::time::Duration::from_millis(settle_ms)); } if FindNextChangeNotification(h).is_err() { return; } f(); }
    });
}
/// calls `f` when a file grows or is written; blocks its thread.
/// shortcut: compares size and write time once a second, because Windows sends no folder event for a file that stays open
pub fn on_write(p: &std::path::Path, mut f: impl FnMut()) -> ! {
    let at = || std::fs::metadata(p).ok().map(|m| (m.len(), m.modified().ok())); let mut last = at();
    loop { std::thread::sleep(std::time::Duration::from_secs(1)); let t = at(); if t != last { last = t; f(); } }
}
pub fn small_thread(name: &str, f: impl FnOnce() + Send + 'static) { let n = name.to_string(); let _ = std::thread::Builder::new().name(n.clone()).stack_size(512 << 10).spawn(move || { if std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).is_err() { log(&format!("{n}: thread stopped by an error")); } }); }
pub fn unix() -> f64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64()) }
pub fn local_offset() -> i64 { use windows::Win32::System::Time::*; let mut t = TIME_ZONE_INFORMATION::default(); let k = unsafe { GetTimeZoneInformation(&mut t) }; -60 * (t.Bias + if k == 2 { t.DaylightBias } else { t.StandardBias }) as i64 }
pub fn open(target: &str) { unsafe { windows::Win32::UI::Shell::ShellExecuteW(None, w!("open"), &HSTRING::from(target), None, None, windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL); } }
pub fn hidden(cmd: &mut std::process::Command) -> &mut std::process::Command { use std::os::windows::process::CommandExt; cmd.creation_flags(0x0800_0000) }
pub fn http(url: &str) -> std::result::Result<String, Option<u16>> {
    static A: std::sync::OnceLock<ureq::Agent> = std::sync::OnceLock::new();
    match A.get_or_init(|| ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(10)).user_agent("FakeLock/2.0").build()).get(url).call() {
        Ok(r) => { use std::io::Read; let mut s = String::new(); r.into_reader().take(8 << 20).read_to_string(&mut s).map_err(|_| None)?; Ok(s) }
        Err(ureq::Error::Status(c, _)) => Err(Some(c)), Err(_) => Err(None),
    }
}
pub fn url(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
