//! The clipboard shelf: the last texts and pictures you copied. Kept in memory only and never in the log; just the texts you pin go to
//! the disk, encrypted (needs.rs).
use crate::{events::*, gfx::*, util::*};
use std::{sync::Arc, time::Duration};
use windows::{core::*, Win32::Foundation::*, Win32::System::{DataExchange::*, Memory::*}};
const DIB: u32 = 8; const TEXT: u32 = 13; const FILES: u32 = 15;
pub const MOST: usize = 24;
/// the page shows four clips, so two places are always left for a new copy
pub const PINS: usize = 2;
/// all clips together; a 4K screenshot takes 33 MB
const ROOM: usize = 80 << 20;
#[derive(Clone, PartialEq)]
pub enum What { Text(String), /// a CF_DIB: a BMP file without its first 14 bytes
    Picture(Arc<Vec<u8>>) }
pub struct Clip { pub what: What, /// made when the page opens
    pub small: Option<Bmp>, /// pinned: it stands first and stays
    pub pin: bool, /// the program it came from: its file and its name. Empty = not known
    pub exe: String, pub name: String, /// when it was copied, in local seconds; 0 = not known
    pub at: i64 }
impl From<What> for Clip { fn from(what: What) -> Self { Clip { what, small: None, pin: false, exe: String::new(), name: String::new(), at: 0 } } }
/// what a card shows; the order is the one of the filter above the cards, after "All"
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sort { Color = 1, Link, Picture, Code, Text }
impl Clip { pub fn sort(&self) -> Sort { match &self.what { What::Picture(_) => Sort::Picture, What::Text(s) => if color(s).is_some() { Sort::Color } else if crate::needs::link(s).is_some() { Sort::Link } else if code(s) { Sort::Code } else { Sort::Text } } } }
/// the places in the list of what a filter lets through; 0 = everything
pub fn shown(list: &[Clip], filter: usize) -> Vec<usize> { (0..list.len()).filter(|i| filter == 0 || list[*i].sort() as usize == filter).collect() }
/// "#1219ED", "#fff" or "rgb(18, 25, 237)"
pub fn color(s: &str) -> Option<[u8; 3]> {
    let s = s.trim(); if let Some(h) = s.strip_prefix('#') { if !h.bytes().all(|b| b.is_ascii_hexdigit()) { return None; } let n = |i: usize, w: usize| u8::from_str_radix(&h[i * w..(i + 1) * w].repeat(3 - w), 16).ok(); return match h.len() { 3 => Some([n(0, 1)?, n(1, 1)?, n(2, 1)?]), 6 | 8 => Some([n(0, 2)?, n(1, 2)?, n(2, 2)?]), _ => None }; }
    let v: Vec<u8> = s.strip_prefix("rgb(")?.strip_suffix(')')?.split(',').map(|n| n.trim().parse().ok()).collect::<Option<_>>()?; v.try_into().ok()
}
/// a guess: two different signs of a program are enough
pub fn code(s: &str) -> bool {
    let s: String = s.chars().take(4000).collect(); let ends = s.lines().filter(|l| l.trim_end().ends_with(['{', '}', ';'])).count(); let word = |k: &&str| s.lines().any(|l| l.trim_start().starts_with(*k));
    let signs = [ends > 0, ends > 2, ["fn ", "def ", "func ", "class ", "import ", "from ", "const ", "let ", "var ", "public ", "private ", "return ", "#include", "use ", "SELECT ", "<!DOCTYPE", "if (", "for (", "$ "].iter().any(|k| word(&k)), s.contains("()") || s.contains(");"), ["=>", "->", "::", "==", "!=", "&&", "</", "/>", " = "].iter().any(|k| s.contains(k)), s.lines().any(|l| l.starts_with("    ") || l.starts_with('\t'))];
    signs.iter().filter(|b| **b).count() >= 2
}
/// the parts of a program that have a colour: from, length (both in UTF-16), and which: 0 a word of the language, 1 a text, 2 a number, 3 a remark
pub fn paint(s: &str) -> Vec<(u32, u32, usize)> {
    const WORDS: &[&str] = &["fn", "let", "mut", "pub", "use", "impl", "struct", "enum", "match", "def", "func", "class", "import", "from", "const", "var", "function", "return", "if", "else", "elif", "for", "while", "in", "do", "switch", "case", "break", "continue", "new", "public", "private", "static", "void", "int", "float", "bool", "string", "async", "await", "try", "catch", "except", "with", "as", "true", "false", "True", "False", "None", "null", "nil", "self", "this", "SELECT", "FROM", "WHERE"];
    let c: Vec<char> = s.chars().collect(); let len = |a: usize, b: usize| c[a..b].iter().map(|c| c.len_utf16() as u32).sum::<u32>(); let (mut i, mut at, mut out) = (0, 0, vec![]);
    while i < c.len() {
        let line = |from: usize| (from..c.len()).find(|n| c[*n] == '\n').unwrap_or(c.len()); let word = |c: &char| c.is_alphanumeric() || *c == '_';
        let (end, k) = if c[i] == '"' || c[i] == '`' { let e = line(i); ((i + 1..e).find(|n| c[*n] == c[i] && c[*n - 1] != '\\').map_or(e, |n| n + 1), Some(1)) } else if c[i] == '/' && c.get(i + 1) == Some(&'/') || c[i] == '#' && c.get(i + 1) == Some(&' ') { (line(i), Some(3)) }
            else if word(&c[i]) { let e = (i..c.len()).find(|n| !word(&c[*n])).unwrap_or(c.len()); let w: String = c[i..e].iter().collect(); (e, if c[i].is_ascii_digit() { Some(2) } else if WORDS.contains(&w.as_str()) { Some(0) } else { None }) } else { (i + 1, None) };
        let n = len(i, end); if let Some(k) = k { out.push((at, n, k)); } at += n; i = end;
    } out
}
impl What { fn len(&self) -> usize { match self { What::Text(s) => s.len(), What::Picture(d) => d.len() } } }
/// the pinned ones, then newest first; the same thing again only moves to the front
pub fn push(list: &mut Vec<Clip>, new: impl Into<Clip>) {
    // a clip that comes back from this shelf keeps the program it first came from
    let new = new.into(); let c = match list.iter().position(|c| c.what == new.what) { Some(i) if list[i].pin => return, Some(i) => { let old = list.remove(i); Clip { at: new.at.max(old.at), ..old } } None => new }; let n = pins(list); list.insert(n, c);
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
pub fn read() -> Option<What> {
    let _open = open(HWND::default())?; if secret() || has(FILES) { return None; }
    if has(TEXT) { let b = bytes(TEXT, 2 << 20)?; let u: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect(); let s = String::from_utf16_lossy(&u); return (!s.trim().is_empty()).then_some(What::Text(s)); }
    if !has(DIB) { return None; } let mut b = bytes(DIB, ROOM)?; let end = layout(&b)?.1; b.truncate(end); Some(What::Picture(Arc::new(b)))
}
/// the first lines of a program as they stand, without the indent they share
pub fn block(s: &str) -> String {
    let v: Vec<String> = s.lines().filter(|l| !l.trim().is_empty()).take(4).map(|l| l.replace('\t', "  ").chars().take(80).collect()).collect(); let n = v.iter().map(|l| l.chars().take_while(|c| *c == ' ').count()).min().unwrap_or(0);
    v.iter().map(|l| l.chars().skip(n).collect::<String>()).collect::<Vec<_>>().join("\n")
}
/// on its own thread: a program may take long to hand over what it copied. `exe`: the file of that program
pub fn fetch(exe: String) { small_thread("clipboard", || if let Some(w) = read() { let ours = std::env::current_exe().map_or(false, |p| p.to_string_lossy().eq_ignore_ascii_case(&exe)); let (exe, name) = if ours { (data_dir().join("FakeLock.exe").to_string_lossy().to_string(), "PlayIsland".into()) } else { let n = if exe.is_empty() { exe.clone() } else { crate::needs::program(&exe) }; (exe, n) }; send(Ev::Clip(w, exe, name)); }); }
/// which copy this is; Windows counts them
pub fn number() -> u32 { unsafe { GetClipboardSequenceNumber() } }
/// reads what was just copied for one of the tools, not for the history. `f` also gets the number of that copy
pub fn take(f: impl FnOnce(Option<What>, u32) -> Ev + Send + 'static) { small_thread("clipboard", move || { std::thread::sleep(Duration::from_millis(60)); /* some programs write twice */ let w = read(); let n = number(); /* after the read: some programs hand the text over only then, and Windows can count that too */ send(f(w, n)); }); }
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
    #[test] fn keeps_the_newest() { let mut l = vec![]; for i in 0..MOST + 3 { push(&mut l, What::Text(i.to_string())); } push(&mut l, What::Text("5".into())); let s: Vec<_> = l.iter().map(|c| match &c.what { What::Text(s) => s.as_str(), _ => "" }).collect(); assert_eq!((s.len(), &s[..4], s[MOST - 1]), (MOST, &["5", "26", "25", "24"][..], "3")); }
    #[test] fn keeps_its_program() { let c = |s: &str, exe: &str, at| Clip { exe: exe.into(), at, ..What::Text(s.into()).into() }; let mut l = vec![]; push(&mut l, c("a", "word", 5)); push(&mut l, c("b", "x", 6)); push(&mut l, c("a", "ours", 9)); assert_eq!((l.len(), l[0].exe.as_str(), l[0].at), (2, "word", 9)); push(&mut l, What::Text("a".into())); assert_eq!(l[0].at, 9); }
    #[test] fn sorts() {
        let k = |s: &str| Clip::from(What::Text(s.into())).sort(); assert_eq!(["#1219ED", " #fff ", "rgb(18, 25, 237)", "#12", "#ggg", "rgb(300, 1, 1)", "#文1"].map(k), [Sort::Color, Sort::Color, Sort::Color, Sort::Text, Sort::Text, Sort::Text, Sort::Text]); assert_eq!((color("#fff"), color("#1219ED80")), (Some([255; 3]), Some([18, 25, 237])));
        assert_eq!(k("https://example.com/a"), Sort::Link); for s in ["fn main() {\n    println!(\"hello\");\n}", "def f(x):\n    return x == 2", "const a = 1;", "<div>\n    <br/>\n</div>"] { assert_eq!(k(s), Sort::Code, "{s}"); }
        for s in ["Meet at the library at 3 pm. Bring the laptop, the charger; and the notes.", "Shopping:\n- milk\n- bread", "from Sam: see you at 10", "明天十点见"] { assert_eq!(k(s), Sort::Text, "{s}"); }
        let l: Vec<Clip> = ["a", "#fff", "b", "#000"].map(|s| What::Text(s.into()).into()).into(); assert_eq!((shown(&l, 0).len(), shown(&l, Sort::Color as usize), shown(&l, Sort::Link as usize).len()), (4, vec![1, 3], 0));
    }
    #[test] fn paints() { let s = "let 名 = \"a\\\"b\"; // x"; let u: Vec<u16> = s.encode_utf16().collect(); let v: Vec<_> = paint(s).into_iter().map(|(a, n, k)| (String::from_utf16_lossy(&u[a as usize..(a + n) as usize]), k)).collect(); assert_eq!(v, [("let".into(), 0), ("\"a\\\"b\"".into(), 1), ("// x".to_string(), 3)]); assert!(paint("\"").len() == 1); assert_eq!(block("\n    a {\n      b\n    }"), "a {\n  b\n}"); }
    #[test] fn pins_stay() {
        let t = |s: &str| What::Text(s.into()); let mut l = vec![]; for s in ["a", "b", "c"] { push(&mut l, t(s)); } let s = |l: &Vec<Clip>| l.iter().map(|c| match &c.what { What::Text(s) => s.clone(), _ => "?".into() }).collect::<String>();
        assert!(pin(&mut l, 2)); assert_eq!(s(&l), "acb"); assert!(pin(&mut l, 2)); assert_eq!(s(&l), "abc"); assert!(!pin(&mut l, 2), "two at most"); for i in 0..9 { push(&mut l, t(&i.to_string())); } assert_eq!(s(&l), "ab876543210c"); push(&mut l, t("b")); assert_eq!(s(&l), "ab876543210c"); l.truncate(6);
        assert!(pin(&mut l, 0)); assert_eq!(s(&l), "ba8765"); push(&mut l, What::Picture(Arc::new(vec![1]))); assert_eq!(s(&l), "b?a8765"); assert!(!pin(&mut l, 1)); assert!(!pin(&mut l, 9));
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
