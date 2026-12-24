//! The clipboard shelf: the last texts and pictures you copied. Kept in memory only and never in the log; just the texts you pin go to
//! the disk, encrypted (needs.rs).
use crate::{events::*, gfx::*, util::*};
use std::{sync::Arc, time::Duration};
use windows::{core::*, Win32::Foundation::*, Win32::System::{DataExchange::*, Memory::*}};
const DIB: u32 = 8; const TEXT: u32 = 13; const FILES: u32 = 15;
pub const MOST: usize = 6;
/// the narrow page shows three clips, so one place is always left for a new copy
pub const PINS: usize = 2;
/// all clips together; a 4K screenshot takes 33 MB
const ROOM: usize = 80 << 20;
#[derive(Clone, PartialEq)]
pub enum What { Text(String), /// a CF_DIB: a BMP file without its first 14 bytes
    Picture(Arc<Vec<u8>>) }
pub struct Clip { pub what: What, /// made when the page opens
    pub small: Option<Bmp>, /// pinned: it stands first and stays
    pub pin: bool }
impl What { fn len(&self) -> usize { match self { What::Text(s) => s.len(), What::Picture(d) => d.len() } } }
/// the pinned ones, then newest first; the same thing again only moves to the front
pub fn push(list: &mut Vec<Clip>, what: What) {
    let c = match list.iter().position(|c| c.what == what) { Some(i) if list[i].pin => return, Some(i) => list.remove(i), None => Clip { what, small: None, pin: false } }; let n = pins(list); list.insert(n, c);
    while list.len() > MOST || list.len() > n + 1 && list.iter().map(|c| c.what.len()).sum::<usize>() > ROOM { list.pop(); }
}
pub fn pins(list: &[Clip]) -> usize { list.iter().filter(|c| c.pin).count() }
/// pins a text or lets it go again. False = nothing changed: a picture, or all places are taken
pub fn pin(list: &mut Vec<Clip>, i: usize) -> bool {
    let n = pins(list); let Some(c) = list.get(i) else { return false }; if !c.pin && (n >= PINS || !matches!(c.what, What::Text(_))) { return false; }
    let mut c = list.remove(i); c.pin = !c.pin; let to = if c.pin { n } else { n - 1 }; list.insert(to, c); true
}
/// where the pixels start and where they end. The bytes come from another program, so nothing in them is trusted
fn layout(d: &[u8]) -> Option<(usize, usize)> {
    let n = |i: usize| Some(u32::from_le_bytes(d.get(i..i + 4)?.try_into().ok()?)); let (head, w, h, how, used) = (n(0)? as u64, n(4)? as i32, (n(8)? as i32).unsigned_abs() as u64, n(16)?, n(32)? as u64); let bits = n(12)? as u64 >> 16;
    if !(40..=124).contains(&head) || !(1..=32768).contains(&w) || !(1..=32768).contains(&h) || !matches!(bits, 1 | 4 | 8 | 16 | 24 | 32) || !matches!(how, 0 | 3) || used > 256 { return None; }
    let masks = if head == 40 && how == 3 { 12 } else { 0 }; let colours = if used > 0 { used } else if bits <= 8 { 1 << bits } else { 0 };
    let start = head + masks + 4 * colours; let end = start + (w as u64 * bits + 31) / 32 * 4 * h; (end <= d.len() as u64).then_some((start as usize, end as usize))
}
/// the picture as a BMP file, for the decoder
pub fn bmp(d: &[u8]) -> Option<Vec<u8>> {
    let (start, end) = layout(d)?; let mut v = b"BM".to_vec(); for n in [end as u32 + 14, 0, start as u32 + 14] { v.extend(n.to_le_bytes()); } v.extend(&d[..end]); Some(v)
}
/// the start of a text as it stands on its card: no empty lines, no indent
pub fn lines(s: &str) -> String { s.lines().map(str::trim).filter(|l| !l.is_empty()).take(8).map(|l| l.chars().take(120).collect::<String>()).collect::<Vec<_>>().join("\n") }

struct Open; impl Drop for Open { fn drop(&mut self) { unsafe { let _ = CloseClipboard(); } } }
/// another program may still hold the clipboard
fn open(owner: HWND) -> Option<Open> { for _ in 0..6 { if unsafe { OpenClipboard(owner).is_ok() } { return Some(Open); } std::thread::sleep(Duration::from_millis(20)); } None }
fn has(f: u32) -> bool { unsafe { IsClipboardFormatAvailable(f).is_ok() } }
fn bytes(f: u32, most: usize) -> Option<Vec<u8>> { unsafe {
    let h = HGLOBAL(GetClipboardData(f).ok()?.0); let n = GlobalSize(h); if n == 0 || n > most { return None; } let p = GlobalLock(h); if p.is_null() { return None; }
    let v = std::slice::from_raw_parts(p as *const u8, n).to_vec(); let _ = GlobalUnlock(h); Some(v)
} }
/// password managers mark what no history may keep
fn secret() -> bool { let f = |n: PCWSTR| unsafe { RegisterClipboardFormatW(n) };
    has(f(w!("ExcludeClipboardContentFromMonitorProcessing"))) || has(f(w!("Clipboard Viewer Ignore"))) || { let k = f(w!("CanIncludeInClipboardHistory")); has(k) && bytes(k, 64).map_or(true, |b| b.iter().take(4).all(|x| *x == 0)) } }
fn read() -> Option<What> {
    let _open = open(HWND::default())?; if secret() || has(FILES) { return None; }
    if has(TEXT) { let b = bytes(TEXT, 2 << 20)?; let u: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect(); let s = String::from_utf16_lossy(&u); return (!s.trim().is_empty()).then_some(What::Text(s)); }
    if !has(DIB) { return None; } let mut b = bytes(DIB, ROOM)?; let end = layout(&b)?.1; b.truncate(end); Some(What::Picture(Arc::new(b)))
}
/// on its own thread: a program may take long to hand over what it copied
pub fn fetch() { small_thread("clipboard", || if let Some(w) = read() { send(Ev::Clip(w)); }); }
/// puts a clip back, ready for Ctrl + V. `owner`: a window of ours, Windows needs one. `hide`: no clipboard history may keep it, ours neither
pub fn put(what: &What, owner: HWND, hide: bool) -> bool {
    let (f, b) = match what { What::Text(s) => (TEXT, s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect::<Vec<u8>>()), What::Picture(d) => (DIB, d.to_vec()) };
    unsafe {
        let Ok(h) = GlobalAlloc(GMEM_MOVEABLE, b.len()) else { return false }; let p = GlobalLock(h); if p.is_null() { let _ = GlobalFree(h); return false; } std::ptr::copy_nonoverlapping(b.as_ptr(), p as *mut u8, b.len()); let _ = GlobalUnlock(h);
        // once it is set the memory belongs to Windows
        let done = open(owner).map_or(false, |_open| EmptyClipboard().is_ok() && (!hide || mark()) && SetClipboardData(f, HANDLE(h.0)).is_ok()); if !done { let _ = GlobalFree(h); } done
    }
}
/// the mark of password managers; the clipboard is open
unsafe fn mark() -> bool { let Ok(h) = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, 4) else { return false }; let ok = SetClipboardData(RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing")), HANDLE(h.0)).is_ok(); if !ok { let _ = GlobalFree(h); } ok }
/// a plain picture in the clipboard format
pub fn test_picture(w: i32, h: i32) -> Vec<u8> { let mut d = vec![]; for n in [40u32, w as u32, h as u32, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] { d.extend(n.to_le_bytes()); } d.extend(std::iter::repeat(0x80).take((w * h * 4) as usize)); d }
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn keeps_the_newest() { let mut l = vec![]; for i in 0..9 { push(&mut l, What::Text(i.to_string())); } push(&mut l, What::Text("5".into())); let s: Vec<_> = l.iter().map(|c| match &c.what { What::Text(s) => s.as_str(), _ => "" }).collect(); assert_eq!(s, ["5", "8", "7", "6", "4", "3"]); }
    #[test] fn pins_stay() {
        let t = |s: &str| What::Text(s.into()); let mut l = vec![]; for s in ["a", "b", "c"] { push(&mut l, t(s)); } let s = |l: &Vec<Clip>| l.iter().map(|c| match &c.what { What::Text(s) => s.clone(), _ => "?".into() }).collect::<String>();
        assert!(pin(&mut l, 2)); assert_eq!(s(&l), "acb"); assert!(pin(&mut l, 2)); assert_eq!(s(&l), "abc"); assert!(!pin(&mut l, 2), "two at most"); for i in 0..9 { push(&mut l, t(&i.to_string())); } assert_eq!(s(&l), "ab8765"); push(&mut l, t("b")); assert_eq!(s(&l), "ab8765");
        assert!(pin(&mut l, 0)); assert_eq!(s(&l), "ba8765"); push(&mut l, What::Picture(Arc::new(vec![1]))); assert_eq!(s(&l), "b?a876"); assert!(!pin(&mut l, 1)); assert!(!pin(&mut l, 9));
    }
    #[test] fn stays_in_its_room() { let mut l = vec![]; for i in 0..4u8 { push(&mut l, What::Picture(Arc::new(vec![i; 33 << 20]))); } assert_eq!(l.len(), 2); }
    #[test] fn reads_pictures() {
        let mut d = test_picture(4, 3); d.extend([9; 20]); let b = bmp(&d).unwrap(); assert_eq!((b.len(), &b[..2], b[10]), (14 + 40 + 48, &b"BM"[..], 54));
        assert!(bmp(&d[..60]).is_none()); assert!(bmp(&[]).is_none()); let mut bad = d.clone(); bad[4..8].copy_from_slice(&i32::MAX.to_le_bytes()); assert!(bmp(&bad).is_none()); bad = d.clone(); bad[8..12].copy_from_slice(&i32::MIN.to_le_bytes()); assert!(bmp(&bad).is_none());
    }
    /// on a window station of its own, so the real clipboard stays as it is: cargo test own_clipboard -- --ignored
    #[test] #[ignore] fn own_clipboard() { unsafe {
        use windows::Win32::System::StationsAndDesktops::*; let s = CreateWindowStationW(PCWSTR::null(), 0, 0x37F, None).unwrap(); SetProcessWindowStation(s).unwrap();
        for w in [What::Text("héllo\n拼".into()), What::Picture(Arc::new(test_picture(37, 21)))] { assert!(put(&w, HWND::default(), false)); assert!(read() == Some(w)); }
        assert!(put(&What::Text("123456".into()), HWND::default(), true)); assert!(read().is_none());
        { let _o = open(HWND::default()).unwrap(); let h = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, 4).unwrap(); SetClipboardData(RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing")), HANDLE(h.0)).unwrap(); } assert!(read().is_none());
    } }
    #[test] fn short_text() { assert_eq!(lines("\n\n   a\n\n\tb  \n"), "a\nb"); }
}
