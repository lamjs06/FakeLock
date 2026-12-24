//! The battery of a Logitech wireless mouse, asked over its receiver with HID++ 2.0. It only reads; nothing on the mouse changes.
use crate::{events::*, util::*};
use std::time::{Duration, Instant};
use windows::{core::*, Win32::Foundation::*, Win32::Storage::FileSystem::*, Win32::System::{Threading::*, IO::*}};
/// our mark in each question, so answers meant for G HUB are left alone
const US: u8 = 0x0B;
/// level in percent and whether it charges, from the answer to UNIFIED_BATTERY or BATTERY_STATUS. 0 means the mouse does not know
fn level(a: &[u8]) -> Option<(u8, bool)> { let b = *a.get(4)?; (1..=100).contains(&b).then(|| (b, matches!(a.get(6), Some(1..=4)))) }
/// one warning each time the level falls to 20 % or below
pub fn runs_low(old: Option<u8>, new: u8, charging: bool) -> bool { new <= 20 && !charging && old.map_or(true, |o| o > 20) }

struct Link { h: HANDLE, ev: HANDLE }
impl Drop for Link { fn drop(&mut self) { unsafe { let _ = CloseHandle(self.h); let _ = CloseHandle(self.ev); } } }
impl Link {
    fn open(p: &[u16]) -> Result<Link> { unsafe {
        let p: Vec<u16> = p.iter().copied().chain([0]).collect(); let h = CreateFileW(PCWSTR(p.as_ptr()), 0xC0000000, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAG_OVERLAPPED, None)?;
        match CreateEventW(None, true, false, None) { Ok(ev) => Ok(Link { h, ev }), Err(e) => { let _ = CloseHandle(h); Err(e) } }
    } }
    /// waits for the transfer; one that takes too long is called off and has ended before this returns, so Windows never writes into a freed buffer
    fn finish(&self, started: Result<()>, o: &OVERLAPPED, ms: u32) -> Option<usize> { unsafe {
        if let Err(e) = started { if e.code() != ERROR_IO_PENDING.to_hresult() { return None; } }
        if WaitForSingleObject(self.ev, ms) != WAIT_OBJECT_0 { let _ = CancelIoEx(self.h, Some(o)); }
        let mut n = 0; GetOverlappedResult(self.h, o, &mut n, true).ok().map(|_| n as usize)
    } }
    fn ask(&self, feature: u8, function: u8, args: &[u8]) -> Option<[u8; 64]> {
        // shortcut: device 1 only, right for a receiver with one mouse; ask 1 to 6 when a Unifying or Bolt receiver with more devices must work
        let mut q = [0u8; 20]; q[..4].copy_from_slice(&[0x11, 1, feature, function << 4 | US]); q[4..4 + args.len()].copy_from_slice(args);
        let fresh = || OVERLAPPED { hEvent: self.ev, ..Default::default() };
        let mut o = fresh(); let s = unsafe { WriteFile(self.h, Some(&q), None, Some(&mut o)) }; self.finish(s, &o, 500)?;
        let end = Instant::now() + Duration::from_millis(700);
        loop {
            let left = end.saturating_duration_since(Instant::now()).as_millis() as u32; if left == 0 { return None; }
            let mut a = [0u8; 64]; let mut o = fresh(); let s = unsafe { ReadFile(self.h, Some(&mut a), None, Some(&mut o)) }; self.finish(s, &o, left)?;
            if a[1] == 1 && a[2] == feature && a[3] == q[3] { return Some(a); }
            if a[1] == 1 && matches!(a[2], 0xFF | 0x8F) && a[3] == feature && a[4] == q[3] { return None; }
        }
    }
    /// where the mouse keeps this feature
    fn feature(&self, id: u16) -> Option<u8> { self.ask(0, 0, &id.to_be_bytes()).map(|a| a[4]).filter(|i| *i != 0) }
    fn battery(&self) -> Option<(u8, bool)> {
        // a keyboard has the same kind of receiver: only a mouse (type 3) counts
        let n = self.feature(0x0005)?; if self.ask(n, 2, &[])?[4] != 3 { return None; }
        if let Some(f) = self.feature(0x1004) { return level(&self.ask(f, 1, &[])?); }
        level(&self.ask(self.feature(0x1000)?, 0, &[])?)
    }
}
enum Said { NoReceiver, Asleep, Level(u8, bool) }
fn read() -> Said {
    let all: Vec<_> = crate::lenovo::hid_paths().into_iter().filter(|s| { let s = String::from_utf16_lossy(s).to_lowercase(); s.contains("vid_046d&pid_c5") && s.contains("mi_02&col02") }).collect();
    if all.is_empty() { return Said::NoReceiver; }
    all.iter().find_map(|p| Link::open(p).ok()?.battery()).map_or(Said::Asleep, |(b, c)| Said::Level(b, c))
}
pub fn start() {
    small_thread("mouse", || { let mut last = None; loop {
        // a mouse sleeps soon after it lies still: look again earlier, or a short use between two looks is missed
        let (now, wait) = match read() { Said::NoReceiver => (None, 300), Said::Asleep => (last, 60), Said::Level(b, c) => (Some((b, c)), 300) };
        if now != last { log(&match now { Some((b, _)) => format!("mouse battery: {b} %"), None => "mouse receiver gone".into() }); last = now; }
        send(Ev::Mouse(now));   // each time, so the switch in Settings works without a restart
        std::thread::sleep(Duration::from_secs(wait));
    } });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn reads_the_level() { let a = |b, s| [0x11, 1, 5, US, b, 50, s]; assert_eq!(level(&a(90, 0)), Some((90, false))); assert_eq!(level(&a(50, 1)), Some((50, true))); assert_eq!(level(&a(0, 0)), None); assert_eq!(level(&a(200, 0)), None); assert_eq!(level(&[0x11]), None); }
    #[test] fn warns_once() { let mut old = None; let mut said = vec![]; for b in [90, 50, 20, 5, 100, 15] { if runs_low(old, b, false) { said.push(b); } old = Some(b); } assert_eq!(said, [20, 15]); assert!(!runs_low(Some(50), 10, true)); }
    /// needs the real mouse, awake: cargo test real_mouse -- --ignored --nocapture
    #[test] #[ignore] fn real_mouse() { let t = Instant::now(); match read() { Said::Level(b, c) => println!("mouse {b} % charging {c}, {} ms", t.elapsed().as_millis()), Said::Asleep => panic!("asleep"), Said::NoReceiver => panic!("no receiver") } }
}
